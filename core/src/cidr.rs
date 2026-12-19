use netdev::ipnet::IpNet;
use std::net::Ipv4Addr;

pub fn cidr(input: &str) -> Result<String, String> {
    let net: IpNet = input
        .trim()
        .parse()
        .map_err(|_| "請輸入 IPv4/IPv6 和合法前綴，例如 192.0.2.1/24 或 2001:db8::1/64")?;
    let network = net.trunc();
    let prefix = net.prefix_len();
    let bits = net.max_prefix_len() - prefix;
    let size = 1u128
        .checked_shl(bits.into())
        .map(|n| n.to_string())
        .unwrap_or_else(|| "340282366920938463463374607431768211456".into());
    let range = match net {
        IpNet::V4(v4) => {
            let reserved = u32::from(prefix < 31);
            let first = Ipv4Addr::from(u32::from(v4.network()) + reserved);
            let last = Ipv4Addr::from(u32::from(v4.broadcast()) - reserved);
            let count = u64::from(u32::from(last) - u32::from(first)) + 1;
            let broadcast = if prefix < 31 {
                v4.broadcast().to_string()
            } else {
                "—".into()
            };
            format!(
                "遮罩 {}\n廣播 {broadcast}\n可用範圍 {first} – {last}\n可用數量 {count}",
                v4.netmask()
            )
        }
        IpNet::V6(v6) => format!(
            "位址範圍 {} – {}\nIPv6 無廣播",
            v6.network(),
            v6.broadcast()
        ),
    };
    Ok(format!("網段 {network}\n位址總數 {size}\n{range}"))
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn boundaries() {
        for (input, expected) in [
            ("192.0.2.99/24", "192.0.2.1 – 192.0.2.254"),
            ("192.0.2.1/31", "192.0.2.0 – 192.0.2.1"),
            ("255.255.255.255/32", "255.255.255.255 – 255.255.255.255"),
            ("2001:db8::1/127", "2001:db8:: – 2001:db8::1"),
            ("::1/128", "::1 – ::1"),
            ("::/0", "340282366920938463463374607431768211456"),
            ("0.0.0.0/0", "4294967294"),
        ] {
            assert!(cidr(input).unwrap().contains(expected), "{input}")
        }
        for bad in ["localhost/8", "::1/129", "127.0.0.1/33", "::1"] {
            assert!(cidr(bad).is_err())
        }
    }
}
