//! Alamat jaringan untuk pembatasan laju dan jeda login: daftar CIDR kampus dan pengelompokan IP klien.

use std::{
    net::{IpAddr, Ipv6Addr},
    str::FromStr,
};

/// Prefiks terpendek yang diterima. Lebih pendek dari ini hampir pasti salah ketik, dan akan memberi batas longgar
/// kepada sebagian besar internet.
const PREFIKS_MIN_V4: u8 = 8;
const PREFIKS_MIN_V6: u8 = 32;

/// Satu blok CIDR, mis. `203.0.113.0/24` atau `2001:db8::/48`. Alamat tanpa `/n` berarti satu alamat saja.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Cidr {
    alamat: IpAddr,
    prefiks: u8,
}

/// Bit awalan sepanjang `prefiks` dari alamat selebar `lebar` bit.
fn awalan(nilai: u128, lebar: u8, prefiks: u8) -> u128 {
    if prefiks == 0 {
        0
    } else {
        nilai >> (lebar - prefiks)
    }
}

fn sebagai_angka(ip: IpAddr) -> (u128, u8) {
    match ip {
        IpAddr::V4(a) => (u128::from(u32::from(a)), 32),
        IpAddr::V6(a) => (u128::from(a), 128),
    }
}

impl Cidr {
    pub fn memuat(&self, ip: IpAddr) -> bool {
        let (a, lebar_a) = sebagai_angka(self.alamat);
        let (b, lebar_b) = sebagai_angka(ip.to_canonical());
        lebar_a == lebar_b && awalan(a, lebar_a, self.prefiks) == awalan(b, lebar_b, self.prefiks)
    }
}

impl FromStr for Cidr {
    type Err = String;

    fn from_str(s: &str) -> Result<Self, String> {
        let (alamat, prefiks) = match s.trim().split_once('/') {
            Some((a, p)) => (a, Some(p)),
            None => (s.trim(), None),
        };
        let alamat: IpAddr = alamat
            .parse()
            .map_err(|_| format!("\"{s}\" bukan alamat IP atau CIDR"))?;
        let (lebar, minimum) = match alamat {
            IpAddr::V4(_) => (32, PREFIKS_MIN_V4),
            IpAddr::V6(_) => (128, PREFIKS_MIN_V6),
        };
        let prefiks = match prefiks {
            None => lebar,
            Some(p) => p
                .parse::<u8>()
                .ok()
                .filter(|p| (minimum..=lebar).contains(p))
                .ok_or_else(|| {
                    format!("\"{s}\": panjang prefiks harus antara {minimum} dan {lebar}")
                })?,
        };
        Ok(Self { alamat, prefiks })
    }
}

/// Kunci per klien untuk batas laju dan jeda login. IPv6 dikelompokkan per /64: satu perangkat biasanya memegang
/// seluruh /64, sehingga alamat penuh akan memberi ember baru setiap kali alamatnya diganti.
pub fn kelompok_ip(ip: IpAddr) -> IpAddr {
    match ip.to_canonical() {
        IpAddr::V6(a) => IpAddr::V6(Ipv6Addr::from(u128::from(a) & !u128::from(u64::MAX))),
        v4 => v4,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ip(s: &str) -> IpAddr {
        s.parse().unwrap()
    }

    #[test]
    fn cidr_v4_dan_v6_memuat_hanya_bloknya() {
        let a: Cidr = "203.0.113.64/26".parse().unwrap();
        assert!(a.memuat(ip("203.0.113.64")) && a.memuat(ip("203.0.113.127")));
        assert!(!a.memuat(ip("203.0.113.128")) && !a.memuat(ip("203.0.113.63")));
        // IPv4 yang dipetakan ke IPv6 dikenali sebagai IPv4.
        assert!(a.memuat(ip("::ffff:203.0.113.70")));
        assert!(!a.memuat(ip("2001:db8::1")));

        let b: Cidr = "2001:db8:1::/48".parse().unwrap();
        assert!(b.memuat(ip("2001:db8:1:ffff::9")));
        assert!(!b.memuat(ip("2001:db8:2::1")) && !b.memuat(ip("203.0.113.64")));

        let satu: Cidr = "198.51.100.7".parse().unwrap();
        assert!(satu.memuat(ip("198.51.100.7")) && !satu.memuat(ip("198.51.100.8")));
    }

    #[test]
    fn cidr_rusak_atau_terlalu_luas_ditolak() {
        for rusak in [
            "kampus",
            "203.0.113.0/33",
            "203.0.113.0/",
            "0.0.0.0/0",
            "10.0.0.0/7",
            "::/0",
            "2001:db8::/16",
        ] {
            assert!(rusak.parse::<Cidr>().is_err(), "{rusak}");
        }
    }

    #[test]
    fn ipv6_dikelompokkan_per_64_dan_ipv4_utuh() {
        assert_eq!(
            kelompok_ip(ip("2001:db8:1:2:aaaa::1")),
            kelompok_ip(ip("2001:db8:1:2:ffff:ffff:ffff:ffff"))
        );
        assert_ne!(
            kelompok_ip(ip("2001:db8:1:2::1")),
            kelompok_ip(ip("2001:db8:1:3::1"))
        );
        assert_eq!(kelompok_ip(ip("203.0.113.5")), ip("203.0.113.5"));
        assert_eq!(kelompok_ip(ip("::ffff:203.0.113.5")), ip("203.0.113.5"));
    }
}
