//! The container of the title's resource files, and the way back. A file is
//! 16 bytes of head, then the structures, then the buffers. In the file a
//! pointer is a number from `MAIN` or from `DATA` on; the title replaces it
//! after loading, and stops the game if one lies outside (0x4DA6315).
//!
//! Read in the title's code: the head (0x28CED60), the parts (0x4EFC910,
//! 0x4EFCAA0), the pointers (0x4DA62A0). A part can have a big and a small
//! piece, which the title loads to two places. This writer makes one piece
//! per part, so that nothing can lie across two.

use std::cell::RefCell;

use super::Block;

pub(super) const MAIN: u64 = 0x5000_0000;
pub(super) const DATA: u64 = 0x6000_0000;
/// 0x1F says that the content is not compressed.
const PLAIN: u32 = 0x1F00;
const HEAD: usize = 16;
/// Far more than a floor needs, and far below what the head can say.
const MOST: usize = 0x0400_0000;
/// Byte 8 of every root points to such a room. The title writes the list of
/// the loaded pieces into it (0x4DA6330): 0x10 bytes, then 8 for each of at
/// most four.
pub(super) const PIECES: usize = 0x30;

/// What the measuring run has to give before a file may be written: a struct
/// with room for a missing value, and its complete form.
macro_rules! measured {
    ($(#[$meta:meta])* $open:ident => $full:ident {
        $($(#[$about:meta])* $field:ident: $kind:ty, $line:literal;)*
    }) => {
        $(#[$meta])*
        #[derive(Clone, Debug)]
        pub(super) struct $open {
            $($(#[$about])* pub $field: Option<$kind>,)*
        }

        #[derive(Clone, Debug, PartialEq)]
        pub(super) struct $full {
            $($(#[$about])* pub $field: $kind,)*
        }

        impl $open {
            /// All of them, or the names of those not measured yet.
            pub(super) fn complete(&self) -> Result<$full, String> {
                let missing: Vec<&str> = [
                    $(self.$field.is_none().then_some(concat!(stringify!($field), " (", $line, ")")),)*
                ]
                .into_iter()
                .flatten()
                .collect();
                match self {
                    Self { $($field: Some($field),)* } => Ok($full { $($field: $field.clone(),)* }),
                    _ => Err(format!("not measured: {}", missing.join(", "))),
                }
            }
        }
    };
}
pub(super) use measured;

/// The title takes a file with version 0 for plain bytes (0xF63B0), and its
/// head for the root.
fn some(version: u8) -> Result<(), String> {
    if version == 0 {
        return Err("version 0 is not for resource files".into());
    }
    Ok(())
}

/// One part of a file while it is made. Every room in it starts as zeros.
pub(super) struct Part {
    base: u64,
    bytes: Vec<u8>,
}

impl Part {
    fn new(base: u64) -> Self {
        Self {
            base,
            bytes: Vec::new(),
        }
    }

    /// A new room of `len` bytes; the pointer to it.
    pub(super) fn room(&mut self, len: usize, align: usize) -> u64 {
        let at = self.bytes.len().next_multiple_of(align);
        self.bytes.resize(at + len, 0);
        self.base + at as u64
    }

    /// `bytes` at `to` in the room at `at`.
    pub(super) fn put(&mut self, at: u64, to: usize, bytes: &[u8]) {
        let from = (at - self.base) as usize + to;
        self.bytes[from..from + bytes.len()].copy_from_slice(bytes);
    }

    pub(super) fn half(&mut self, at: u64, to: usize, v: u16) {
        self.put(at, to, &v.to_le_bytes());
    }

    pub(super) fn word(&mut self, at: u64, to: usize, v: u32) {
        self.put(at, to, &v.to_le_bytes());
    }

    pub(super) fn long(&mut self, at: u64, to: usize, v: u64) {
        self.put(at, to, &v.to_le_bytes());
    }

    pub(super) fn floats(&mut self, at: u64, to: usize, v: &[f32]) {
        for (i, v) in v.iter().enumerate() {
            self.word(at, to + 4 * i, v.to_bits());
        }
    }

    /// Its size as in the head, in steps of 16 bytes below 64 KiB and of
    /// 64 KiB above, after filling it up to that.
    fn close(&mut self) -> Result<u32, String> {
        let len = self.bytes.len().next_multiple_of(16);
        let len = if len < 0x1_0000 {
            len
        } else {
            len.next_multiple_of(0x1_0000)
        };
        if len > MOST {
            return Err(format!("{len:#x} bytes are too many for one part"));
        }
        self.bytes.resize(len, 0);
        Ok(len as u32)
    }
}

pub(super) struct Writer {
    pub(super) main: Part,
    pub(super) data: Part,
}

impl Writer {
    pub(super) fn new() -> Self {
        Self {
            main: Part::new(MAIN),
            data: Part::new(DATA),
        }
    }

    pub(super) fn file(mut self, version: u8) -> Result<Vec<u8>, String> {
        some(version)?;
        let sizes = [self.main.close()?, self.data.close()?];
        if sizes[0] == 0 {
            return Err("a file without a root".into());
        }
        let mut out = Vec::with_capacity(HEAD + (sizes[0] + sizes[1]) as usize);
        for word in [
            u32::from_le_bytes(*b"RSC8"),
            PLAIN | u32::from(version),
            sizes[0] | u32::from(version >> 4),
            sizes[1] | u32::from(version & 15),
        ] {
            out.extend(word.to_le_bytes());
        }
        out.append(&mut self.main.bytes);
        out.append(&mut self.data.bytes);
        Ok(out)
    }
}

/// A file read back, with a note of every room that a pointer led to.
pub(super) struct Reader {
    main: Vec<u8>,
    data: Vec<u8>,
    seen: RefCell<Vec<(u64, u64, &'static str)>>,
}

impl Reader {
    pub(super) fn open(bytes: &[u8], version: u8) -> Result<Self, String> {
        some(version)?;
        let head = Block(bytes.get(..HEAD).ok_or("shorter than its head")?.to_vec());
        let [magic, kind, main, data] = head.words::<4>(0);
        if magic != u32::from_le_bytes(*b"RSC8") {
            return Err(format!("magic {magic:08X}"));
        }
        if kind != PLAIN | u32::from(version) {
            return Err(format!("version and compression {kind:08X}"));
        }
        if (main & 15) << 4 | data & 15 != u32::from(version) {
            return Err("the sizes hold another version".into());
        }
        let size = |v: u32| match (v & 0xFFFF_0000, v & 0xFFF0) {
            (0, small) => Ok(small as usize),
            (big, 0) => Ok(big as usize),
            _ => Err("a part in two pieces".to_owned()),
        };
        let (main, data) = (size(main)?, size(data)?);
        if bytes.len() != HEAD + main + data {
            return Err(format!(
                "{} bytes, but the head says {}",
                bytes.len(),
                HEAD + main + data
            ));
        }
        Ok(Self {
            main: bytes[HEAD..HEAD + main].to_vec(),
            data: bytes[HEAD + main..].to_vec(),
            seen: RefCell::default(),
        })
    }

    /// The room of `len` bytes which the pointer `at` leads to.
    pub(super) fn room(
        &self,
        what: &'static str,
        at: u64,
        len: usize,
        align: u64,
    ) -> Result<Block, String> {
        let (base, part) = if at >= DATA {
            (DATA, &self.data)
        } else {
            (MAIN, &self.main)
        };
        let inside = at
            .checked_sub(base)
            .map(|from| from as usize)
            .and_then(|from| part.get(from..from.checked_add(len)?));
        let Some(bytes) = inside else {
            return Err(format!("{what}: {at:X} with {len:X} bytes lies outside"));
        };
        if at % align != 0 {
            return Err(format!("{what}: {at:X} is not a multiple of {align}"));
        }
        self.seen.borrow_mut().push((at, at + len as u64, what));
        Ok(Block(bytes.to_vec()))
    }

    /// Nothing may be written twice, and nothing may be left which no
    /// pointer leads to.
    pub(super) fn finish(&self) -> Result<(), String> {
        let mut seen = self.seen.borrow().clone();
        seen.sort_unstable();
        for pair in seen.windows(2) {
            if pair[0].1 > pair[1].0 {
                return Err(format!(
                    "{} and {} overlap at {:X}",
                    pair[0].2, pair[1].2, pair[1].0
                ));
            }
        }
        for (base, part) in [(MAIN, &self.main), (DATA, &self.data)] {
            let mut from = 0;
            let mut rooms: Vec<_> = seen
                .iter()
                .filter(|s| (s.0 >= DATA) == (base == DATA))
                .map(|s| ((s.0 - base) as usize, (s.1 - base) as usize))
                .collect();
            rooms.push((part.len(), part.len()));
            for (start, end) in rooms {
                if let Some(i) = (from..start).find(|&i| part[i] != 0) {
                    return Err(format!("no pointer leads to {:X}", base + i as u64));
                }
                from = end;
            }
        }
        Ok(())
    }
}

/// `Ok` if both are the same, else what differs.
pub(super) fn same<T: PartialEq + std::fmt::Debug>(
    what: &str,
    found: T,
    wanted: T,
) -> Result<(), String> {
    if found == wanted {
        Ok(())
    } else {
        Err(format!("{what}: {found:X?} instead of {wanted:X?}"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    measured! {
        Open => Full {
            one: u32, "M3 one";
            two: [f32; 2], "M4 two";
        }
    }

    #[test]
    fn a_missing_value_is_named_and_none_is_invented() {
        let mut v = Open {
            one: None,
            two: None,
        };
        assert_eq!(
            v.complete().unwrap_err(),
            "not measured: one (M3 one), two (M4 two)"
        );
        v.two = Some([1., 2.]);
        assert_eq!(v.complete().unwrap_err(), "not measured: one (M3 one)");
        v.one = Some(7);
        assert_eq!(
            v.complete(),
            Ok(Full {
                one: 7,
                two: [1., 2.]
            })
        );
    }

    fn small(main: usize, data: usize) -> Vec<u8> {
        let mut w = Writer::new();
        let a = w.main.room(main, 16);
        w.main.word(a, 0, 5);
        if data > 0 {
            let b = w.data.room(data, 16);
            w.data.word(b, data - 4, 9);
        }
        w.file(0xB1).unwrap()
    }

    #[test]
    fn the_head_holds_the_version_and_the_sizes() {
        let f = small(0x24, 0x10);
        let head: Vec<u32> = f[..16]
            .chunks(4)
            .map(|c| u32::from_le_bytes(c.try_into().unwrap()))
            .collect();
        // 0x1FB1 for a plain model file, the version once more in the sizes.
        assert_eq!(head, [0x3843_5352, 0x1FB1, 0x3B, 0x11]);
        assert_eq!(f.len(), 16 + 0x30 + 0x10);
        // From 64 KiB on: one big piece, never a big and a small one.
        let f = small(0x20, 0x1_0010);
        assert_eq!(&f[12..16], &0x0002_0001u32.to_le_bytes());
        assert_eq!(f.len(), 16 + 0x20 + 0x2_0000);
        assert_eq!(small(0x20, 0xFFF0).len(), 16 + 0x20 + 0xFFF0);
        assert!(
            Writer::new()
                .file(1)
                .unwrap_err()
                .contains("without a root")
        );
        let mut w = Writer::new();
        w.main.room(0x10, 16);
        assert!(w.file(0).unwrap_err().contains("version 0"));
        assert!(Reader::open(&small(0x20, 0), 0).is_err());
        let mut w = Writer::new();
        w.main.room(0x10, 16);
        w.data.room(MOST + 1, 16);
        assert!(w.file(1).unwrap_err().contains("too many"));
    }

    #[test]
    fn the_reader_refuses_every_damaged_head() {
        let good = small(0x20, 0x10);
        assert!(Reader::open(&good, 0xB1).is_ok());
        assert!(Reader::open(&good, 0x2F).is_err());
        assert!(Reader::open(&good[..good.len() - 1], 0xB1).is_err());
        assert!(Reader::open(&good[..9], 0xB1).is_err());
        for i in 0..16 {
            for bit in 0..8 {
                let mut bad = good.clone();
                bad[i] ^= 1 << bit;
                assert!(Reader::open(&bad, 0xB1).is_err(), "byte {i} bit {bit}");
            }
        }
    }

    #[test]
    fn a_pointer_outside_an_overlap_and_a_forgotten_room_are_found() {
        let f = small(0x20, 0x20);
        let r = Reader::open(&f, 0xB1).unwrap();
        for (at, len) in [
            (MAIN - 1, 1),
            (0, 1),
            (MAIN + 0x20, 1),
            (MAIN + 0x10, 0x11),
            (DATA + 0x20, 1),
            (u64::MAX, 1),
            (DATA, usize::MAX),
        ] {
            assert!(r.room("x", at, len, 1).is_err(), "{at:X} {len:X}");
        }
        assert!(r.room("x", MAIN + 8, 8, 16).is_err());
        assert!(
            r.finish()
                .unwrap_err()
                .contains("no pointer leads to 50000000")
        );
        assert_eq!(r.room("a", MAIN, 0x10, 16).unwrap().word(0), 5);
        assert!(
            r.finish()
                .unwrap_err()
                .contains("no pointer leads to 6000001C")
        );
        r.room("b", DATA + 0x10, 0x10, 16).unwrap();
        assert_eq!(r.finish(), Ok(()));
        r.room("c", DATA + 0x1C, 4, 4).unwrap();
        assert!(r.finish().unwrap_err().contains("overlap"));
    }
}
