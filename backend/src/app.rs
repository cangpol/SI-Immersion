use std::{sync::Arc, time::Duration};

use axum::{
    body::Body,
    http::{header, HeaderName, Method, Request},
    middleware::{from_fn, from_fn_with_state},
    routing::get,
    Json, Router,
};
use sqlx::{postgres::PgPoolOptions, PgPool};
use tower_http::{
    catch_panic::CatchPanicLayer,
    cors::{AllowOrigin, CorsLayer},
    limit::RequestBodyLimitLayer,
    trace::{DefaultOnResponse, TraceLayer},
};
use tracing::Level;
use utoipa::OpenApi;

use crate::{
    audit, auth,
    auth::{
        email::{EmailLog, EmailSmtp, EmailTidakDikonfigurasi, PengirimEmail},
        oidc::OidcCache,
    },
    config::{Konfigurasi, Lingkungan},
    error::{BodyGalat, GalatApi},
    konteks::KonteksPermintaan,
    middleware::{
        dengan_batas_jaringan, header_keamanan, konteks_permintaan, normalisasi_galat, Ember,
        X_REQUEST_ID,
    },
    modules::{
        asesmen::{self, koreksi as krk, penilaian as pnl, rekognisi as rkg},
        berkas::{self, BodyAksi, RingkasanBerkas},
        gate::{
            self, keputusan as kep, konfigurasi as konf, paket as pak, sk as sk_gate, JenisGate,
        },
        inbox::{self, HalamanInbox, JumlahPerStatus, TugasInbox},
        kesehatan::{self, StatusEmail, StatusLayanan, StatusSehat},
        keuangan::{self, komponen as kmp, tagihan as tgh},
        laporan::{
            self, dashboard as dsb, dashboard_peran as dpr, ekspor as eks, indikator as ind,
        },
        matching::{
            self, bursa as brs, kandidat as kan, la as lear, penempatan as pen, preferensi as pref,
            rekomendasi as rek,
        },
        mitra::{
            self, lowongan, pks as pks_mitra, AksiMitra, BodyAksiMitra, BodyProfil, BodyUndang,
            DetailMitra, HalamanMitra, HasilUndang, JenisMitra, RingkasanMitra,
        },
        monitoring::{
            self, kasus as ksus, kunjungan as kjg, peringatan as prn, progress_report as prg,
        },
        outcome::{
            self, cpl as cpl_out, ppepp as ppp, rekap as rkp, survei as srv, tindakan as tdk,
        },
        pelaksanaan::{
            self, antrean as antr, bukti as bukti_log, laporan as lapor, logbook as logb,
        },
        pengguna::{self, impor as impor_pengguna},
        presensi::{self, absen as absn, geo as geografi, izin as izn, keputusan as kptsn},
        program::{
            self, aturan as aturan_skema, AturanDto, BodyKuota, BodyPeriode, BodyProgramBaru,
            PeriodeDto, ProgramDto, SkemaDto,
        },
        siakad as sinkron,
    },
    workflow::{AksiTersedia, StatusBerkas},
};

/// State bersama semua handler.
#[derive(Clone)]
pub struct Status {
    pub db: PgPool,
    pub konfig: Arc<Konfigurasi>,
    pub email: Arc<dyn PengirimEmail>,
    /// `true` hanya bila pengirim SMTP terpasang (konfigurasi lengkap dan bisa dipakai); pencatat log development
    /// tidak dihitung. Dilaporkan /api/health; bukan bukti bahwa server SMTP menerima pesan.
    pub smtp_terpasang: bool,
    /// Pengirim WhatsApp; implementasi awal hanya mencatat ke log.
    pub whatsapp: Arc<dyn crate::integrations::whatsapp::PengirimWhatsapp>,
    /// Tujuan posting rekognisi ke SIAKAD; ekspor berkas bila `SIAKAD_EKSPOR_DIR` terisi.
    pub siakad_sink: Arc<dyn crate::integrations::siakad_sink::SiakadSink>,
    pub oidc: Arc<OidcCache>,
    /// Kosong bila S3 belum dikonfigurasi: unggah dan unduh dokumen dijawab 503.
    pub penyimpanan: Option<crate::integrations::penyimpanan::Penyimpanan>,
    /// Koneksi role `immersion_sinkron` (satu-satunya penulis cermin SIAKAD). Kosong bila belum dikonfigurasi:
    /// unggah SIAKAD lewat layar dijawab 503.
    pub db_sinkron: Option<PgPool>,
    /// Batas laju login mitra per akun (hash email) + IP.
    pub batas_akun: Arc<Ember<([u8; 32], std::net::IpAddr)>>,
}

impl Status {
    /// Pengirim email dipilih dari konfigurasi: SMTP bila lengkap; bila tidak, development mencatat ke log dan production
    /// memakai implementasi yang belum dikonfigurasi (login mitra menjawab 503 dengan pesan jelas).
    pub fn baru(db: PgPool, konfig: Konfigurasi) -> Self {
        let smtp = konfig.smtp.as_ref().and_then(|c| match EmailSmtp::baru(c) {
            Ok(s) => Some(Arc::new(s) as Arc<dyn PengirimEmail>),
            Err(e) => {
                tracing::error!(galat = %e, "konfigurasi SMTP tidak dapat dipakai; email tidak dikirim");
                None
            }
        });
        let smtp_terpasang = smtp.is_some();
        if !smtp_terpasang && konfig.lingkungan == Lingkungan::Production {
            tracing::error!(
                "PERINGATAN: SMTP belum dikonfigurasi atau tidak dapat dipakai. Login mitra menjawab 503 dan notifikasi email tidak terkirim. Lihat RUNBOOK bagian Email."
            );
        }
        let email: Arc<dyn PengirimEmail> = match (smtp, konfig.lingkungan) {
            (Some(s), _) => s,
            (None, Lingkungan::Development) => Arc::new(EmailLog),
            (None, Lingkungan::Production) => Arc::new(EmailTidakDikonfigurasi),
        };
        let konfig_ekspor = konfig.siakad_ekspor_dir.clone();
        let batas_akun = Arc::new(Ember::baru(konfig.batas_laju_auth_akun_per_menit));
        // Koneksi malas: baru tersambung saat impor pertama.
        let db_sinkron = konfig.database_url_sinkron.as_deref().and_then(|url| {
            PgPoolOptions::new()
                .max_connections(2)
                .acquire_timeout(Duration::from_secs(3))
                .connect_lazy(url)
                .map_err(
                    |e| tracing::error!(galat = %e, "DATABASE_URL_SINKRON tidak dapat dipakai"),
                )
                .ok()
        });
        let penyimpanan = konfig.s3.as_ref().map(|c| {
            crate::integrations::penyimpanan::Penyimpanan::dari_config(c)
                .expect("konfigurasi S3 sudah divalidasi")
        });
        Self {
            db,
            konfig: Arc::new(konfig),
            email,
            smtp_terpasang,
            whatsapp: Arc::new(crate::integrations::whatsapp::WhatsappLog),
            siakad_sink: match &konfig_ekspor {
                Some(folder) => Arc::new(crate::integrations::siakad_sink::EksporBerkas {
                    folder: folder.clone(),
                }),
                None => Arc::new(crate::integrations::siakad_sink::SinkTidakDikonfigurasi),
            },
            oidc: Arc::new(OidcCache::default()),
            penyimpanan,
            db_sinkron,
            batas_akun,
        }
    }

    pub fn dengan_db_sinkron(mut self, db: PgPool) -> Self {
        self.db_sinkron = Some(db);
        self
    }

    pub fn dengan_penyimpanan(
        mut self,
        penyimpanan: crate::integrations::penyimpanan::Penyimpanan,
    ) -> Self {
        self.penyimpanan = Some(penyimpanan);
        self
    }

    pub fn dengan_email(mut self, email: Arc<dyn PengirimEmail>) -> Self {
        self.email = email;
        self
    }

    pub fn dengan_siakad_sink(
        mut self,
        sink: Arc<dyn crate::integrations::siakad_sink::SiakadSink>,
    ) -> Self {
        self.siakad_sink = sink;
        self
    }

    pub fn dengan_whatsapp(
        mut self,
        whatsapp: Arc<dyn crate::integrations::whatsapp::PengirimWhatsapp>,
    ) -> Self {
        self.whatsapp = whatsapp;
        self
    }
}

#[derive(OpenApi)]
#[openapi(
    info(title = "Portal Immersion UPITRA", version = "0.1.0"),
    paths(
        kesehatan::sehat,
        kesehatan::siap,
        auth::saya::saya,
        auth::saya::keluar,
        auth::saya::lihat_whatsapp,
        auth::saya::atur_whatsapp,
        auth::dev::masuk_dev,
        auth::mitra::masuk,
        auth::mitra::verifikasi_otp,
        auth::sandi::ganti,
        auth::sandi::lupa,
        auth::sandi::reset,
        auth::oidc::masuk,
        auth::oidc::callback,
        pengguna::daftar,
        pengguna::pilihan,
        pengguna::lihat,
        pengguna::beri_peran,
        pengguna::cabut_peran,
        impor_pengguna::impor,
        sinkron::lihat,
        sinkron::unggah,
        berkas::daftar::daftar,
        berkas::lihat,
        berkas::jalankan,
        berkas::pendaftaran::saya,
        berkas::pendaftaran::daftar,
        berkas::pendaftaran::simpan_isian,
        berkas::pembimbing::daftar,
        berkas::pembimbing::jalankan,
        berkas::dokumen::unggah,
        berkas::dokumen::unduh,
        brs::bursa,
        pref::lihat,
        pref::simpan,
        rek::daftar,
        rek::rekomendasi,
        kan::per_berkas,
        kan::shortlist,
        kan::untuk_mitra,
        kan::aksi,
        pen::lihat_catatan,
        pen::simpan_catatan,
        pen::tetapkan,
        lear::lihat,
        lear::tandatangani,
        lear::amandemen,
        pak::daftar,
        pak::detail,
        pak::susun,
        kep::aksi,
        sk_gate::unduh,
        kep::catatan,
        konf::lihat,
        konf::ubah,
        inbox::inbox,
        logb::daftar,
        logb::detail,
        logb::simpan,
        logb::aksi,
        antr::antrean,
        lapor::daftar,
        lapor::unggah,
        lapor::aksi,
        lapor::unduh,
        bukti_log::unggah,
        bukti_log::unduh,
        bukti_log::hapus,
        absn::absen,
        absn::daftar,
        absn::foto,
        kptsn::aksi,
        presensi::ringkasan::ringkasan,
        presensi::kode::kode,
        izn::ajukan_lokasi,
        izn::ajukan_bukti,
        izn::aksi,
        izn::bukti,
        ksus::buka,
        ksus::daftar,
        ksus::detail,
        ksus::calon_penanggung_jawab,
        ksus::aksi,
        kjg::jadwalkan,
        kjg::daftar,
        kjg::detail,
        kjg::aksi,
        kjg::unggah_lampiran,
        kjg::unduh_lampiran,
        kjg::calon_petugas,
        prg::isi,
        prg::daftar,
        pnl::lihat,
        pnl::isi_nilai,
        pnl::daftar,
        pnl::daftar_berkas,
        pnl::aksi,
        rkg::lihat,
        rkg::daftar,
        rkg::posting,
        krk::ajukan,
        krk::daftar,
        krk::detail,
        krk::aksi,
        kmp::tambah,
        kmp::daftar_program,
        kmp::daftar,
        tgh::terbitkan,
        tgh::daftar,
        tgh::aksi,
        tgh::per_berkas,
        srv::daftar_instrumen,
        srv::buat_instrumen,
        srv::tambah_pertanyaan,
        srv::hapus_pertanyaan,
        srv::aksi_instrumen,
        srv::tugas,
        cpl_out::ketercapaian,
        rkp::rekap,
        srv::kirim_jawaban,
        ppp::baca,
        ppp::simpan,
        ppp::aksi,
        tdk::daftar,
        tdk::buat,
        tdk::aksi,
        ind::indikator,
        dsb::operasional,
        dsb::prodi,
        dpr::berkas_saya,
        dpr::bimbingan,
        dpr::mitra,
        dpr::keuangan,
        eks::ekspor,
        prn::ambang,
        prn::atur_ambang,
        prn::peringatan,
        mitra::daftar,
        mitra::undang,
        mitra::mentor::tim,
        mitra::mentor::undang,
        mitra::mentor::aksi_akun,
        mitra::mentor::tautkan,
        mitra::mentor::penempatan,
        mitra::lihat,
        mitra::isi_profil,
        mitra::jalankan_aksi,
        pks_mitra::buat,
        pks_mitra::perpanjang,
        pks_mitra::jalankan_aksi,
        pks_mitra::akan_berakhir,
        lowongan::daftar,
        lowongan::atur_kode_absen,
        lowongan::program_tersedia,
        lowongan::lihat,
        lowongan::buat,
        lowongan::ubah,
        lowongan::jalankan_aksi,
        lowongan::tambah_titik,
        lowongan::ubah_titik,
        lowongan::hapus_titik,
        lowongan::verifikasi_titik,
        program::daftar_skema,
        program::daftar_periode,
        program::buat_periode,
        program::ubah_periode,
        program::daftar_program,
        program::buat_program,
        program::ubah_program,
        program::lihat_aturan,
        program::ubah_aturan,
    ),
    components(schemas(
        StatusLayanan,
        StatusSehat,
        StatusEmail,
        BodyGalat,
        auth::saya::Saya,
        auth::saya::StatusWhatsapp,
        auth::saya::BodyWhatsapp,
        auth::peran::Peran,
        auth::peran::PeranBerlaku,
        auth::peran::Cakupan,
        auth::dev::MasukDev,
        auth::mitra::MasukMitra,
        auth::mitra::TantanganOtp,
        auth::mitra::VerifikasiOtp,
        auth::sandi::GantiSandi,
        auth::sandi::LupaSandi,
        auth::sandi::TantanganReset,
        auth::sandi::ResetSandi,
        pengguna::ModeImpor,
        pengguna::RingkasanPengguna,
        pengguna::HalamanPengguna,
        pengguna::PilihanPeran,
        pengguna::PilihanProdi,
        pengguna::PilihanPengguna,
        pengguna::StatusPeran,
        pengguna::PeranTercatat,
        pengguna::DetailPengguna,
        pengguna::BodyBeriPeran,
        pengguna::BodyCabutPeran,
        impor_pengguna::BarisDiterima,
        impor_pengguna::HasilImporPengguna,
        crate::workflow::peran::JenisCakupan,
        crate::jobs::siakad::BarisDitolak,
        crate::jobs::siakad::JenisPerubahan,
        crate::jobs::siakad::PerubahanBaris,
        crate::jobs::siakad::HasilImpor,
        sinkron::ImporTerakhir,
        sinkron::StatusSinkron,
        sinkron::HasilSinkron,
        BodyAksi,
        RingkasanBerkas,
        berkas::daftar::HalamanDaftarBerkas,
        berkas::daftar::BarisBerkas,
        berkas::daftar::RingkasanPelaksanaan,
        berkas::daftar::KelompokBerkas,
        berkas::detail::DetailPendaftaran,
        berkas::detail::DataAkademik,
        berkas::detail::IsianBerkas,
        berkas::detail::DokumenWajib,
        berkas::detail::HasilSyaratDto,
        berkas::pendaftaran::PendaftaranSaya,
        berkas::pendaftaran::ProfilMahasiswa,
        berkas::pendaftaran::ProgramPendaftaran,
        berkas::pendaftaran::BodyDaftar,
        berkas::pendaftaran::BodyIsian,
        berkas::pembimbing::HalamanPembimbing,
        berkas::pembimbing::BerkasPembimbing,
        berkas::pembimbing::DosenPilihan,
        berkas::pembimbing::DaftarPembimbing,
        berkas::pembimbing::BodyPembimbing,
        berkas::pembimbing::HasilPembimbing,
        crate::workflow::pembimbing::AksiPembimbing,
        berkas::dokumen::DokumenBerkas,
        berkas::dokumen::TautanUnduh,
        pref::LowonganPilihan,
        brs::HalamanBursa,
        brs::LowonganBursa,
        brs::ProgramBursa,
        brs::TitikBursa,
        brs::UrutanBursa,
        pref::PreferensiBerkas,
        pref::BodyPreferensi,
        rek::BerkasMatching,
        rek::TahapMatching,
        rek::HalamanMatching,
        rek::LowonganRekomendasi,
        rek::RekomendasiBerkas,
        kan::KandidatBiro,
        kan::DaftarKandidatBerkas,
        kan::BodyShortlist,
        kan::DokumenKandidat,
        kan::KandidatMitra,
        kan::DaftarKandidatMitra,
        kan::AksiKandidat,
        kan::BodyAksiKandidat,
        kan::HasilKandidat,
        pen::CatatanCpl,
        pen::LowonganDiterima,
        pen::BodyCatatanCpl,
        pen::HasilPenempatan,
        lear::TandaTanganLa,
        lear::VersiLa,
        lear::RingkasanVersiLa,
        lear::DetailLa,
        lear::BodyTandaTangan,
        lear::HasilTandaTangan,
        lear::BodyAmandemen,
        lear::HasilAmandemen,
        JenisGate,
        pak::RingkasanPaket,
        pak::BerkasPaket,
        pak::CatatanDekanDto,
        pak::DetailPaket,
        pak::BerkasTidakLayak,
        pak::HasilSusun,
        pak::DaftarPaket,
        pak::BodyPaketBaru,
        kep::AksiPaket,
        kep::BerkasCoret,
        kep::BodyAksiPaket,
        kep::BodyCatatanDekan,
        konf::PenetapGate,
        konf::KonfigurasiGate,
        konf::DaftarKonfigurasiGate,
        konf::BodyKonfigurasiGate,
        logb::StatusLogbook,
        logb::MingguLogbook,
        logb::DaftarLogbook,
        logb::KegiatanHarian,
        logb::BuktiLogbook,
        logb::PilihanCpl,
        logb::DetailLogbook,
        logb::BodyLogbook,
        logb::AksiLogbook,
        logb::BodyAksiLogbook,
        antr::TahapTenggat,
        antr::TugasPemeriksa,
        antr::AntreanPemeriksa,
        lapor::StatusLaporan,
        lapor::DokumenLaporan,
        lapor::SlotLaporan,
        lapor::DaftarLaporan,
        lapor::AksiLaporan,
        lapor::BodyAksiLaporan,
        absn::JenisPresensi,
        absn::PresensiDto,
        absn::IzinDto,
        absn::HariIni,
        absn::DaftarPresensi,
        absn::TitikPresensi,
        kptsn::AksiPresensi,
        kptsn::BodyAksiPresensi,
        kptsn::HasilKeputusanPresensi,
        izn::BodyIzinLokasi,
        izn::JenisIzinBukti,
        izn::AksiIzin,
        izn::BodyAksiIzin,
        izn::HasilKeputusanIzin,
        geografi::Sebab,
        presensi::jadwal::SlotJadwal,
        presensi::ringkasan::KehadiranProgramDto,
        presensi::kode::KodeAbsen,
        ksus::JenisKasus,
        ksus::AksiKasus,
        ksus::Orang,
        ksus::RiwayatKasus,
        ksus::KasusDto,
        ksus::DetailKasus,
        ksus::BodyBukaKasus,
        ksus::BodyAksiKasus,
        kjg::AksiKunjungan,
        kjg::KunjunganDto,
        kjg::BodyJadwalkan,
        kjg::BodyAksiKunjungan,
        kjg::HasilLampiran,
        kjg::CalonPetugas,
        prg::ProgressReportDto,
        prg::DaftarProgressReport,
        prg::BodyProgressReport,
        pnl::AksiPenilaian,
        pnl::KomponenNilai,
        pnl::SemesterPenilaian,
        pnl::DetailPenilaian,
        pnl::BodyNilai,
        pnl::BodyAksiPenilaian,
        pnl::RingkasanPenilaian,
        pnl::BerkasAsesmen,
        rkg::Syarat,
        rkg::MataKuliah,
        rkg::BarisRekognisi,
        rkg::DetailRekognisi,
        rkg::RingkasanRekognisi,
        krk::AksiKoreksi,
        krk::DampakSemester,
        krk::Dampak,
        krk::PerubahanSkor,
        krk::KoreksiDto,
        krk::UsulSkor,
        krk::BodyKoreksi,
        krk::RingkasanKoreksi,
        krk::BodyAksiKoreksi,
        kmp::KomponenBiayaDto,
        kmp::ProgramKeuangan,
        kmp::BodyKomponen,
        tgh::TagihanDto,
        tgh::AksiTagihan,
        tgh::StatusKeuangan,
        tgh::KeuanganBerkas,
        tgh::HasilTerbit,
        tgh::BodyAksiTagihan,
        srv::InstrumenDto,
        srv::PertanyaanDto,
        srv::BodyInstrumen,
        srv::BodyPertanyaan,
        srv::BodyAksiInstrumen,
        srv::AksiInstrumen,
        srv::TugasSurvei,
        srv::PertanyaanResponden,
        srv::BodyJawaban,
        srv::ButirJawaban,
        srv::HasilJawaban,
        cpl_out::BarisCpl,
        cpl_out::KetercapaianCpl,
        rkp::RekapSurvei,
        rkp::RekapPertanyaan,
        rkp::ItemJumlah,
        ppp::Standar,
        ppp::ButirDto,
        ppp::EvaluasiDto,
        ppp::IsiButir,
        ppp::BodySimpanPpepp,
        ppp::AksiPpepp,
        ppp::BodyAksiPpepp,
        tdk::TindakanDto,
        tdk::SumberTindakan,
        tdk::SasaranTindakan,
        tdk::BodyBuatTindakan,
        tdk::AksiTindakan,
        tdk::BodyAksiTindakan,
        ind::IndikatorPeriode,
        ind::Rasio,
        ind::PesertaSkema,
        ind::IndikatorGate,
        ind::MedianHari,
        ind::IndikatorKasus,
        ind::Kepuasan,
        ind::IndikatorTracer,
        ind::RingkasTindakan,
        dsb::TahapCorong,
        dsb::KuotaProgram,
        dsb::KesiapanGate,
        dsb::KasusTerbuka,
        dsb::DashboardOperasional,
        dsb::TahapProdi,
        dsb::JumlahPerNama,
        dsb::DashboardProdi,
        dpr::LogbookSaya,
        dpr::NilaiSemesterSaya,
        dpr::RingkasanBerkasSaya,
        dpr::DashboardBerkasSaya,
        dpr::MahasiswaBimbingan,
        dpr::DashboardBimbingan,
        dpr::BarisMitra,
        dpr::DashboardMitra,
        dpr::KeuanganProgram,
        dpr::BerkasTertahan,
        dpr::DashboardKeuangan,
        prn::AmbangDto,
        prn::BodyAmbang,
        prn::JenisPeringatan,
        prn::PeringatanDto,
        HalamanInbox,
        TugasInbox,
        JumlahPerStatus,
        RingkasanMitra,
        HalamanMitra,
        DetailMitra,
        HasilUndang,
        BodyUndang,
        mitra::mentor::TimMentor,
        mitra::mentor::AnggotaMentor,
        mitra::mentor::PenempatanMentor,
        mitra::mentor::BodyUndangMentor,
        mitra::mentor::HasilUndangMentor,
        mitra::mentor::AksiAkunMentor,
        mitra::mentor::BodyAksiAkunMentor,
        mitra::mentor::HasilAksiAkunMentor,
        mitra::mentor::BodyTautkanMentor,
        mitra::mentor::BodyMentorPenempatan,
        mitra::mentor::HasilMentorPenempatan,
        crate::workflow::mentor::AksiMentorPenempatan,
        BodyProfil,
        BodyAksiMitra,
        AksiMitra,
        JenisMitra,
        pks_mitra::PksDto,
        pks_mitra::BodyPks,
        pks_mitra::BodyAksiPks,
        pks_mitra::AksiPks,
        pks_mitra::PksAkanBerakhir,
        lowongan::TitikDto,
        lowongan::ProgramPilihan,
        lowongan::RingkasanLowongan,
        lowongan::HalamanLowongan,
        lowongan::DetailLowongan,
        lowongan::BodyKodeAbsen,
        lowongan::BodyBuatLowongan,
        lowongan::BodyUbahLowongan,
        lowongan::BodyTitik,
        lowongan::AksiLowongan,
        lowongan::BodyAksiLowongan,
        SkemaDto,
        PeriodeDto,
        BodyPeriode,
        ProgramDto,
        BodyProgramBaru,
        BodyKuota,
        AturanDto,
        aturan_skema::IsiAturan,
        aturan_skema::SyaratEligibilitas,
        aturan_skema::JenisLaporan,
        aturan_skema::KomponenRubrik,
        aturan_skema::PenilaiKomponen,
        aturan_skema::Frekuensi,
        AksiTersedia,
        StatusBerkas,
        crate::workflow::Aksi,
    ))
)]
pub struct DokumenApi;

async fn openapi() -> Json<utoipa::openapi::OpenApi> {
    Json(DokumenApi::openapi())
}

async fn tidak_ditemukan() -> GalatApi {
    GalatApi::dari_status(axum::http::StatusCode::NOT_FOUND)
}

pub fn bangun_router(status: Status) -> Router {
    rakit(status, Router::new())
}

/// Merakit router + seluruh middleware. `tambahan` dipakai tes untuk memasang rute uji
/// yang melewati middleware yang sama persis dengan produksi; produksi memanggil `bangun_router`.
pub fn rakit(status: Status, tambahan: Router<Status>) -> Router {
    let konfig = status.konfig.clone();

    // Batas ukuran body: rute umum memakai MAX_BODY_BYTES; rute unggah punya batas 5 MB dan batas lajunya sendiri.
    let umum = Router::new()
        .merge(kesehatan::rute())
        .merge(auth::rute(&konfig))
        .merge(berkas::rute())
        .merge(inbox::rute())
        .merge(matching::rute())
        .merge(gate::rute())
        .merge(pelaksanaan::rute())
        .merge(presensi::rute())
        .merge(monitoring::rute())
        .merge(keuangan::rute())
        .merge(outcome::rute())
        .merge(laporan::rute())
        .merge(asesmen::rute())
        .merge(program::rute())
        .merge(mitra::rute())
        .merge(pengguna::rute())
        .merge(sinkron::rute())
        .route("/api/docs/openapi.json", get(openapi))
        .merge(tambahan)
        .layer(RequestBodyLimitLayer::new(konfig.maks_body_byte));
    let router = Router::new()
        .merge(umum)
        .merge(berkas::dokumen::rute_unggah(konfig.percaya_proxy))
        .merge(pelaksanaan::bukti::rute_unggah(konfig.percaya_proxy))
        .merge(pelaksanaan::laporan::rute_unggah(konfig.percaya_proxy))
        .merge(presensi::absen::rute_unggah(konfig.percaya_proxy))
        .merge(presensi::izin::rute_unggah(konfig.percaya_proxy))
        .merge(kjg::rute_unggah(konfig.percaya_proxy))
        .merge(sinkron::rute_unggah(konfig.percaya_proxy))
        .fallback(tidak_ditemukan)
        .with_state(status.clone());

    let cors = CorsLayer::new()
        .allow_origin(AllowOrigin::predicate({
            let sah = konfig.frontend_origin.clone();
            move |asal, _| *asal == sah
        }))
        .allow_credentials(true)
        .allow_methods([
            Method::GET,
            Method::POST,
            Method::PUT,
            Method::PATCH,
            Method::DELETE,
        ])
        .allow_headers([
            header::CONTENT_TYPE,
            HeaderName::from_static("x-csrf-token"),
            X_REQUEST_ID,
        ])
        .expose_headers([X_REQUEST_ID, header::RETRY_AFTER])
        .max_age(Duration::from_secs(600));

    let jejak = TraceLayer::new_for_http()
        .make_span_with(|req: &Request<Body>| {
            let id = req
                .extensions()
                .get::<KonteksPermintaan>()
                .map(|k| k.id_permintaan.as_str())
                .unwrap_or("-");
            // Hanya path, tanpa query string (bisa memuat token).
            tracing::info_span!("http", id_permintaan = %id, metode = %req.method(), path = %req.uri().path())
        })
        .on_response(DefaultOnResponse::new().level(Level::INFO));

    // Urutan: yang ditulis terakhir adalah yang terluar.
    let router = router
        .layer(from_fn_with_state(
            status.clone(),
            auth::middleware::autentikasi,
        ))
        .layer(from_fn_with_state(
            status.db.clone(),
            audit::jaga_audit_mutasi,
        ))
        .layer(CatchPanicLayer::new());
    dengan_batas_jaringan(
        router,
        konfig.batas_laju_per_menit,
        konfig.batas_laju_kampus_per_menit,
        &konfig.jaringan_kampus,
        konfig.percaya_proxy,
    )
    .layer(jejak)
    .layer(from_fn(normalisasi_galat))
    .layer(cors)
    .layer(from_fn_with_state(konfig.hsts_aktif, header_keamanan))
    .layer(from_fn_with_state(konfig.percaya_proxy, konteks_permintaan))
}
