//! A zip of stored (uncompressed) entries, as APPNOTE 6.3 lays it out: each file's local header and bytes, then the
//! central directory and its end record. Every entry is dated 1980-01-01 00:00 and marked UTF-8, so the same files
//! make the same bytes. No ZIP64: a bundle of 4 GiB or more, or of 65 535 files or more, is refused.

const LOCAL: u32 = 0x0403_4b50;
const CENTRAL: u32 = 0x0201_4b50;
const END: u32 = 0x0605_4b50;
/// Version 2.0 (stored entries need no more); made on Unix (3), so the external attributes carry its mode.
const NEEDED: u16 = 20;
const MADE_BY: u16 = 3 << 8 | 20;
/// Bit 11: names are UTF-8.
const UTF8: u16 = 1 << 11;
/// 1980-01-01 00:00 in MS-DOS time and date.
const DOS_TIME: u16 = 0;
const DOS_DATE: u16 = 1 << 5 | 1;
/// A regular file, rw-r--r--.
const FILE_MODE: u32 = 0o100644 << 16;

/// Why a zip was not written: too large for a zip without ZIP64 (nothing was written), or the writer failed.
#[derive(Debug)]
pub(crate) enum ZipError {
    TooLarge(String),
    Write(std::io::Error),
}

pub(crate) fn stored(entries: &[(String, &[u8])], out: &mut impl std::io::Write) -> Result<(), ZipError> {
    // 0xFFFF in the count means "see the ZIP64 record", which this zip has none of.
    if entries.len() >= usize::from(u16::MAX) {
        return Err(ZipError::TooLarge(format!("{} files, more than a zip without ZIP64 holds", entries.len())));
    }
    // Its whole size first, so a zip too large is refused before anything is written.
    let total: usize = entries.iter().map(|(name, bytes)| 30 + 46 + 2 * name.len() + bytes.len()).sum::<usize>() + 22;
    small(total)?;
    let mut written = 0usize;
    let mut central = Vec::new();
    for (name, bytes) in entries {
        let size = small(bytes.len())?;
        let name_len = u16::try_from(name.len()).map_err(|_| ZipError::TooLarge(format!("{name}: name too long")))?;
        let crc = crc32(bytes);
        let common = |b: &mut Vec<u8>| {
            for v in [UTF8, 0, DOS_TIME, DOS_DATE] {
                b.extend(v.to_le_bytes());
            }
            for v in [crc, size, size] {
                b.extend(v.to_le_bytes());
            }
            b.extend(name_len.to_le_bytes());
            b.extend(0u16.to_le_bytes());
        };
        let offset = small(written)?;
        let mut local = Vec::with_capacity(30 + name.len());
        local.extend(LOCAL.to_le_bytes());
        local.extend(NEEDED.to_le_bytes());
        common(&mut local);
        local.extend(name.as_bytes());
        put(out, &mut written, &local)?;
        put(out, &mut written, bytes)?;

        central.extend(CENTRAL.to_le_bytes());
        central.extend(MADE_BY.to_le_bytes());
        central.extend(NEEDED.to_le_bytes());
        common(&mut central);
        // Comment length, disk number, internal attributes.
        for v in [0u16, 0, 0] {
            central.extend(v.to_le_bytes());
        }
        central.extend(FILE_MODE.to_le_bytes());
        central.extend(offset.to_le_bytes());
        central.extend(name.as_bytes());
    }
    let central_at = small(written)?;
    let central_len = small(central.len())?;
    small(written + central.len() + 22)?;
    let count = entries.len() as u16;
    central.extend(END.to_le_bytes());
    for v in [0u16, 0, count, count] {
        central.extend(v.to_le_bytes());
    }
    central.extend(central_len.to_le_bytes());
    central.extend(central_at.to_le_bytes());
    central.extend(0u16.to_le_bytes());
    put(out, &mut written, &central)
}

fn put(out: &mut impl std::io::Write, written: &mut usize, bytes: &[u8]) -> Result<(), ZipError> {
    out.write_all(bytes).map_err(ZipError::Write)?;
    *written += bytes.len();
    Ok(())
}

fn small(n: usize) -> Result<u32, ZipError> {
    u32::try_from(n).ok().filter(|&n| n < u32::MAX).ok_or_else(|| ZipError::TooLarge("the bundle is larger than a zip without ZIP64 holds (4 GiB)".to_owned()))
}

/// CRC-32 (IEEE, reflected), as zip and PNG use it, a byte at a time from its table.
pub(crate) fn crc32(data: &[u8]) -> u32 {
    !data.iter().fold(!0u32, |crc, &byte| CRC_TABLE[((crc ^ u32::from(byte)) & 0xff) as usize] ^ (crc >> 8))
}

const CRC_TABLE: [u32; 256] = {
    let mut table = [0u32; 256];
    let mut n = 0;
    while n < 256 {
        let mut crc = n as u32;
        let mut k = 0;
        while k < 8 {
            crc = if crc & 1 != 0 { 0xedb8_8320 ^ (crc >> 1) } else { crc >> 1 };
            k += 1;
        }
        table[n] = crc;
        n += 1;
    }
    table
};
