//! Reviewed illustrations from the original notes. Never show yesterday's
//! export if a writer edits the diagram, even when its position is unchanged.
use hashcrew::xxhash::xxh3_128;

pub struct Figure {
    pub src: &'static str,
    pub width: u32,
    pub height: u32,
    pub alt: &'static str,
}

pub fn lookup(source: &str) -> Option<Figure> {
    let key = xxh3_128(source.trim().as_bytes());
    let (src, width, height, alt) = match key {
        0x953d9c194ec45d4ae5c8840b69cfdda9 => (
            "/diagrams/hm01-1.svg",
            366,
            335,
            "File transfer between two computers",
        ),
        0xa07983b1020f6312487a1ddcfd0dfb9c => (
            "/diagrams/hm01-2.svg",
            436,
            694,
            "Seven OSI layers and the TCP/IP model",
        ),
        0x66b1ee3a5a19316dd79c8380114b5ca5 => (
            "/diagrams/hm01-3.svg",
            510,
            1562,
            "Data encapsulation and transmission",
        ),
        0xaa306c04e2f1cf979d7cf24d6fb2f21a => (
            "/diagrams/hm01-4.svg",
            650,
            718,
            "Fields in an Ethernet frame",
        ),
        0xa02f8e999af7c91b9c098ad1a78f9c20 => (
            "/diagrams/hm01-5.svg",
            881,
            218,
            "ARP address resolution between hosts",
        ),
        0x60df6ba1443e420bdb617831acbdcde5 => {
            ("/diagrams/hm01-6.svg", 1196, 390, "Fields in an ARP packet")
        }
        0x21ab866da6e4fab6df3b122951de7af9 => {
            ("/diagrams/hm01-7.svg", 1884, 178, "ARP request packet")
        }
        0xe6c4a5e593920cb59445b0204f77a6c0 => {
            ("/diagrams/hm01-8.svg", 1932, 178, "ARP reply packet")
        }
        0x44ff65a54a4faeef3da968fbc409a975 => (
            "/diagrams/hm02-1.svg",
            450,
            321,
            "Socket communication between sender and receiver",
        ),
        0x60da6badf5f49275ff917aa880e2a929 => (
            "/diagrams/hm02-2.svg",
            787,
            732,
            "Socket address structures",
        ),
        0x3376949012f7ec8eae5c209b8ec04e16 => (
            "/diagrams/hm02-4.svg",
            402,
            1032,
            "TCP client and server calls",
        ),
        _ => {
            eprintln!("Unregistered Mermaid diagram {key:032x}. Keeping the original article URL.");
            return None;
        }
    };
    Some(Figure {
        src,
        width,
        height,
        alt,
    })
}
