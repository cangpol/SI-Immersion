//! Penyusun PDF sederhana untuk dokumen resmi teks (SK gate): kop, paragraf, garis, tabel berpindah halaman.
//! Memakai `pdf-writer` hanya untuk struktur berkas (objek, xref); tata letak dihitung di sini.
//!
//! Keterbatasan yang disengaja:
//! - Font Helvetica bawaan PDF (tidak ditanam). Teks dikodekan WinAnsi; aksara di luar WinAnsi diganti `?`.
//! - Aliran isi tidak dikompresi, supaya isi dokumen dapat diperiksa tes dan keluaran deterministik.
//! - Lebar huruf Helvetica dipakai untuk pemotongan baris; huruf di luar ASCII dihitung rata-rata.

use pdf_writer::{Content, Date, Name, Pdf, Rect, Ref, Str, TextStr};

pub const LEBAR: f32 = 595.0;
const TINGGI: f32 = 842.0;
pub const MARGIN_X: f32 = 56.0;
const MARGIN_ATAS: f32 = 60.0;
const MARGIN_BAWAH: f32 = 60.0;

/// Lebar huruf Helvetica untuk U+0020 sampai U+007E, per 1000 satuan.
const LEBAR_REGULER: [u16; 95] = [
    278, 278, 355, 556, 556, 889, 667, 191, 333, 333, 389, 584, 278, 333, 278,
    278, // spasi sampai /
    556, 556, 556, 556, 556, 556, 556, 556, 556, 556, // 0-9
    278, 278, 584, 584, 584, 556, 1015, // : sampai @
    667, 667, 722, 722, 667, 611, 778, 722, 278, 500, 667, 556, 833, 722, 778, 667, 778, 722, 667,
    611, 722, 667, 944, 667, 667, 611, // A-Z
    278, 278, 278, 469, 556, 333, // [ sampai `
    556, 556, 500, 556, 556, 278, 556, 556, 222, 222, 500, 222, 833, 556, 556, 556, 556, 333, 500,
    278, 556, 500, 722, 500, 500, 500, // a-z
    334, 260, 334, 584, // { sampai ~
];

/// Lebar huruf Helvetica-Bold untuk U+0020 sampai U+007E.
const LEBAR_TEBAL: [u16; 95] = [
    278, 333, 474, 556, 556, 889, 722, 238, 333, 333, 389, 584, 278, 333, 278, 278, 556, 556, 556,
    556, 556, 556, 556, 556, 556, 556, 333, 333, 584, 584, 584, 611, 975, 722, 722, 722, 722, 667,
    611, 778, 722, 278, 556, 722, 611, 833, 722, 778, 667, 778, 722, 667, 611, 722, 667, 944, 667,
    667, 611, 333, 278, 333, 584, 556, 333, 556, 611, 556, 611, 556, 333, 611, 611, 278, 278, 556,
    278, 889, 611, 611, 611, 611, 389, 556, 333, 611, 556, 778, 556, 556, 500, 389, 280, 389, 584,
];

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Gaya {
    Biasa,
    Tebal,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Rata {
    Kiri,
    Tengah,
}

enum Op {
    Teks {
        x: f32,
        y: f32,
        ukuran: f32,
        gaya: Gaya,
        teks: Vec<u8>,
    },
    Garis {
        x1: f32,
        x2: f32,
        y: f32,
    },
}

/// Tanggal dan jam dokumen (WIB) untuk metadata PDF; dari data keputusan, bukan jam saat dibangkitkan.
pub struct WaktuDokumen {
    pub tahun: u16,
    pub bulan: u8,
    pub hari: u8,
    pub jam: u8,
    pub menit: u8,
    pub detik: u8,
}

/// Kolom tabel: judul, posisi x dari tepi kiri halaman, dan lebar (untuk pemotongan baris).
pub struct Kolom {
    pub judul: &'static str,
    pub x: f32,
    pub lebar: f32,
}

pub struct BarisTabel {
    pub sel: Vec<String>,
    /// Baris keterangan di bawah baris (mis. alasan pencoretan), menjorok.
    pub keterangan: Option<String>,
}

pub struct DokumenPdf {
    halaman: Vec<Vec<Op>>,
    y: f32,
}

/// WinAnsi: U+0020 sampai U+007E dan U+00A0 sampai U+00FF sama dengan Latin-1; beberapa tanda baca ada di 0x80-0x9F.
fn ke_winansi(c: char) -> u8 {
    match c {
        '\u{20}'..='\u{7e}' | '\u{a0}'..='\u{ff}' => c as u8,
        '\u{20ac}' => 0x80,
        '\u{2026}' => 0x85,
        '\u{2018}' => 0x91,
        '\u{2019}' => 0x92,
        '\u{201c}' => 0x93,
        '\u{201d}' => 0x94,
        '\u{2022}' => 0x95,
        '\u{2013}' => 0x96,
        '\u{2014}' => 0x97,
        '\n' | '\r' | '\t' => b' ',
        _ => b'?',
    }
}

fn kode(teks: &str) -> Vec<u8> {
    teks.chars().map(ke_winansi).collect()
}

fn lebar_byte(b: u8, gaya: Gaya) -> f32 {
    let tabel = match gaya {
        Gaya::Biasa => &LEBAR_REGULER,
        Gaya::Tebal => &LEBAR_TEBAL,
    };
    match b {
        0x20..=0x7e => f32::from(tabel[usize::from(b - 0x20)]),
        _ => 600.0,
    }
}

/// Lebar teks dalam poin pada ukuran huruf tertentu.
pub fn lebar_teks(teks: &str, ukuran: f32, gaya: Gaya) -> f32 {
    kode(teks).iter().map(|b| lebar_byte(*b, gaya)).sum::<f32>() * ukuran / 1000.0
}

/// Memecah satu kata yang lebih lebar dari `lebar` menjadi potongan yang masing-masing muat.
fn pecah_kata(kata: &str, lebar: f32, ukuran: f32, gaya: Gaya) -> Vec<String> {
    if lebar_teks(kata, ukuran, gaya) <= lebar {
        return vec![kata.to_string()];
    }
    let mut hasil = Vec::new();
    let mut potong = String::new();
    for c in kata.chars() {
        potong.push(c);
        if lebar_teks(&potong, ukuran, gaya) > lebar && potong.chars().count() > 1 {
            potong.pop();
            hasil.push(std::mem::take(&mut potong));
            potong.push(c);
        }
    }
    if !potong.is_empty() {
        hasil.push(potong);
    }
    hasil
}

/// Memotong teks menjadi baris yang muat dalam `lebar` poin; baris baru dimulai pada setiap pindah baris.
pub fn bungkus(teks: &str, lebar: f32, ukuran: f32, gaya: Gaya) -> Vec<String> {
    let mut baris: Vec<String> = Vec::new();
    for paragraf in teks.split('\n') {
        let mut kini = String::new();
        for kata in paragraf.split_whitespace() {
            for kata in pecah_kata(kata, lebar, ukuran, gaya) {
                let calon = if kini.is_empty() {
                    kata.clone()
                } else {
                    format!("{kini} {kata}")
                };
                if kini.is_empty() || lebar_teks(&calon, ukuran, gaya) <= lebar {
                    kini = calon;
                } else {
                    baris.push(std::mem::replace(&mut kini, kata));
                }
            }
        }
        baris.push(kini);
    }
    baris
}

impl Default for DokumenPdf {
    fn default() -> Self {
        Self::baru()
    }
}

impl DokumenPdf {
    pub fn baru() -> Self {
        Self {
            halaman: vec![Vec::new()],
            y: TINGGI - MARGIN_ATAS,
        }
    }

    fn halaman_baru(&mut self) {
        self.halaman.push(Vec::new());
        self.y = TINGGI - MARGIN_ATAS;
    }

    fn pastikan_muat(&mut self, tinggi: f32) {
        if self.y - tinggi < MARGIN_BAWAH {
            self.halaman_baru();
        }
    }

    fn op(&mut self, op: Op) {
        self.halaman
            .last_mut()
            .expect("selalu ada satu halaman")
            .push(op);
    }

    pub fn spasi(&mut self, poin: f32) {
        self.y -= poin;
    }

    pub fn garis(&mut self) {
        self.pastikan_muat(8.0);
        let y = self.y;
        self.op(Op::Garis {
            x1: MARGIN_X,
            x2: LEBAR - MARGIN_X,
            y,
        });
        self.y -= 8.0;
    }

    /// Satu paragraf dipotong sesuai lebar. `indent` menggeser tepi kiri; `jarak_bawah` ditambahkan sesudahnya.
    pub fn paragraf(
        &mut self,
        teks: &str,
        ukuran: f32,
        gaya: Gaya,
        rata: Rata,
        indent: f32,
        jarak_bawah: f32,
    ) {
        let lebar = LEBAR - 2.0 * MARGIN_X - indent;
        let tinggi_baris = ukuran * 1.35;
        for baris in bungkus(teks, lebar, ukuran, gaya) {
            self.pastikan_muat(tinggi_baris);
            self.y -= tinggi_baris;
            let x = match rata {
                Rata::Kiri => MARGIN_X + indent,
                Rata::Tengah => (LEBAR - lebar_teks(&baris, ukuran, gaya)) / 2.0,
            };
            let y = self.y;
            self.op(Op::Teks {
                x,
                y,
                ukuran,
                gaya,
                teks: kode(&baris),
            });
        }
        self.y -= jarak_bawah;
    }

    /// Tabel dengan judul kolom yang diulang di setiap halaman. Baris tidak dipotong di tengah.
    pub fn tabel(&mut self, kolom: &[Kolom], baris: &[BarisTabel]) {
        const UKURAN: f32 = 9.5;
        const TINGGI_BARIS: f32 = UKURAN * 1.35;
        let judul = |d: &mut Self| {
            d.pastikan_muat(TINGGI_BARIS * 2.0);
            d.y -= TINGGI_BARIS;
            let y = d.y;
            for k in kolom {
                d.op(Op::Teks {
                    x: k.x,
                    y,
                    ukuran: UKURAN,
                    gaya: Gaya::Tebal,
                    teks: kode(k.judul),
                });
            }
            d.y -= 3.0;
            let y = d.y;
            d.op(Op::Garis {
                x1: MARGIN_X,
                x2: LEBAR - MARGIN_X,
                y,
            });
            d.y -= 2.0;
        };
        judul(self);
        for b in baris {
            let sel: Vec<Vec<String>> = b
                .sel
                .iter()
                .zip(kolom)
                .map(|(teks, k)| bungkus(teks, k.lebar, UKURAN, Gaya::Biasa))
                .collect();
            let n = sel.iter().map(Vec::len).max().unwrap_or(1).max(1);
            let keterangan = b
                .keterangan
                .as_deref()
                .map(|k| bungkus(k, LEBAR - 2.0 * MARGIN_X - 24.0, UKURAN - 0.5, Gaya::Biasa));
            let tinggi = TINGGI_BARIS
                * (n as f32 + keterangan.as_ref().map_or(0.0, |k| k.len() as f32))
                + 3.0;
            if self.y - tinggi < MARGIN_BAWAH {
                self.halaman_baru();
                judul(self);
            }
            let atas = self.y;
            for (i, s) in sel.iter().enumerate() {
                for (j, teks) in s.iter().enumerate() {
                    self.op(Op::Teks {
                        x: kolom[i].x,
                        y: atas - TINGGI_BARIS * (j as f32 + 1.0),
                        ukuran: UKURAN,
                        gaya: Gaya::Biasa,
                        teks: kode(teks),
                    });
                }
            }
            self.y = atas - TINGGI_BARIS * n as f32;
            if let Some(k) = keterangan {
                for teks in k {
                    self.y -= TINGGI_BARIS;
                    let y = self.y;
                    self.op(Op::Teks {
                        x: MARGIN_X + 24.0,
                        y,
                        ukuran: UKURAN - 0.5,
                        gaya: Gaya::Biasa,
                        teks: kode(&teks),
                    });
                }
            }
            self.y -= 3.0;
        }
    }

    /// Menyelesaikan dokumen: menambah kaki halaman ("Halaman i dari n") lalu menulis berkas PDF.
    pub fn selesai(self, judul: &str, kaki: &str, waktu: &WaktuDokumen) -> Vec<u8> {
        let jumlah = self.halaman.len();
        let (katalog, pohon, f_biasa, f_tebal, info) = (
            Ref::new(1),
            Ref::new(2),
            Ref::new(3),
            Ref::new(4),
            Ref::new(5),
        );
        let mut pdf = Pdf::new();
        pdf.catalog(katalog).pages(pohon);
        let halaman_id: Vec<Ref> = (0..jumlah).map(|i| Ref::new(10 + 2 * i as i32)).collect();
        pdf.pages(pohon)
            .kids(halaman_id.iter().copied())
            .count(i32::try_from(jumlah).unwrap_or(i32::MAX));
        pdf.type1_font(f_biasa)
            .base_font(Name(b"Helvetica"))
            .encoding_predefined(Name(b"WinAnsiEncoding"));
        pdf.type1_font(f_tebal)
            .base_font(Name(b"Helvetica-Bold"))
            .encoding_predefined(Name(b"WinAnsiEncoding"));
        {
            let mut d = pdf.document_info(info);
            d.title(TextStr(judul));
            d.producer(TextStr("Portal Immersion UPITRA"));
            d.creation_date(
                Date::new(waktu.tahun)
                    .month(waktu.bulan)
                    .day(waktu.hari)
                    .hour(waktu.jam)
                    .minute(waktu.menit)
                    .second(waktu.detik)
                    .utc_offset_hour(7),
            );
        }
        for (i, ops) in self.halaman.iter().enumerate() {
            let isi_id = Ref::new(11 + 2 * i as i32);
            {
                let mut halaman = pdf.page(halaman_id[i]);
                halaman
                    .media_box(Rect::new(0.0, 0.0, LEBAR, TINGGI))
                    .parent(pohon)
                    .contents(isi_id);
                let mut res = halaman.resources();
                let mut fonts = res.fonts();
                fonts.pair(Name(b"F1"), f_biasa);
                fonts.pair(Name(b"F2"), f_tebal);
            }

            let mut c = Content::new();
            c.set_line_width(0.6);
            c.set_stroke_gray(0.4);
            for op in ops {
                match op {
                    Op::Teks {
                        x,
                        y,
                        ukuran,
                        gaya,
                        teks,
                    } => {
                        let nama = if *gaya == Gaya::Tebal {
                            Name(b"F2")
                        } else {
                            Name(b"F1")
                        };
                        c.begin_text()
                            .set_font(nama, *ukuran)
                            .next_line(*x, *y)
                            .show(Str(teks))
                            .end_text();
                    }
                    Op::Garis { x1, x2, y } => {
                        c.move_to(*x1, *y).line_to(*x2, *y).stroke();
                    }
                }
            }
            let kaki_teks = kode(&format!("{kaki}  |  Halaman {} dari {jumlah}", i + 1));
            c.begin_text()
                .set_font(Name(b"F1"), 8.0)
                .next_line(MARGIN_X, 32.0)
                .show(Str(&kaki_teks))
                .end_text();
            pdf.stream(isi_id, &c.finish());
        }
        pdf.finish()
    }
}

#[cfg(test)]
mod tes {
    use super::*;

    #[test]
    fn winansi_memetakan_latin1_dan_mengganti_aksara_lain() {
        assert_eq!(kode("Rene"), b"Rene");
        assert_eq!(kode("é"), [0xe9]);
        assert_eq!(kode("a\u{2013}b"), [b'a', 0x96, b'b']);
        assert_eq!(kode("漢"), b"?");
        assert_eq!(kode("a\nb\tc"), b"a b c");
    }

    #[test]
    fn bungkus_memotong_pada_spasi_dan_menghormati_lebar() {
        let teks = "satu dua tiga empat lima enam tujuh delapan sembilan sepuluh";
        let lebar = 90.0;
        let baris = bungkus(teks, lebar, 10.0, Gaya::Biasa);
        assert!(baris.len() > 1);
        assert!(
            baris
                .iter()
                .all(|b| lebar_teks(b, 10.0, Gaya::Biasa) <= lebar),
            "{baris:?}"
        );
        assert_eq!(baris.join(" "), teks, "tidak ada kata yang hilang");
    }

    #[test]
    fn bungkus_memecah_kata_yang_lebih_lebar_dari_baris_dan_mengikuti_baris_baru() {
        let baris = bungkus(&"W".repeat(60), 100.0, 10.0, Gaya::Biasa);
        assert!(baris.len() > 1);
        assert!(baris
            .iter()
            .all(|b| lebar_teks(b, 10.0, Gaya::Biasa) <= 100.0));
        assert_eq!(baris.concat(), "W".repeat(60));
        assert_eq!(bungkus("a\nb", 100.0, 10.0, Gaya::Biasa), ["a", "b"]);
        assert_eq!(bungkus("", 100.0, 10.0, Gaya::Biasa), [""]);
    }

    #[test]
    fn huruf_tebal_lebih_lebar_dari_biasa() {
        assert!(lebar_teks("Rektor", 10.0, Gaya::Tebal) > lebar_teks("Rektor", 10.0, Gaya::Biasa));
    }
}
