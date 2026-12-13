use super::*;

const HBM_FATAL: [u64; 4] = [0xbaa000000004081b, 0, 0x209600090f00, 0x5d000000];
const HBM_CORRECTED: [u64; 16] = [
    0xffff,
    0xdc2040000000011b,
    0,
    0xd008000801000000,
    0x25000001ff,
    0x209600191f00,
    0xa000000,
    0,
    0,
    0,
    0xd008000801000000,
    0,
    0,
    0,
    0,
    0,
];
const BOOT_MESSAGES: [u64; 4] = [0x3c000228a4, 0x3c001228a4, 0x3c002228a4, 0x3c003128a4];

fn record(sections: &[([u8; 16], u16, &[u64])]) -> Vec<u8> {
    let mut record = vec![0; HEADER + sections.len() * DESCRIPTOR];
    record[..4].copy_from_slice(b"CPER");
    record[6..10].copy_from_slice(&u32::MAX.to_le_bytes());
    record[10..12].copy_from_slice(&(sections.len() as u16).to_le_bytes());
    for (i, &(guid, context, words)) in sections.iter().enumerate() {
        let offset = record.len();
        let length = CONTEXT + 16 + size_of_val(words);
        let descriptor = &mut record[HEADER + i * DESCRIPTOR..][..DESCRIPTOR];
        descriptor[..4].copy_from_slice(&(offset as u32).to_le_bytes());
        descriptor[4..8].copy_from_slice(&(length as u32).to_le_bytes());
        descriptor[9] = 1;
        descriptor[16..32].copy_from_slice(&guid);

        record.resize(offset + CONTEXT + 16, 0);
        if guid != CRASH_DUMP {
            // One error information entry and one register context entry.
            record[offset] = 4;
            record[offset + 1] = 1;
        }
        let context_offset = offset + CONTEXT;
        record[context_offset..][..2].copy_from_slice(&context.to_le_bytes());
        record[context_offset + 2..][..2].copy_from_slice(&(size_of_val(words) as u16).to_le_bytes());
        record.extend(words.iter().flat_map(|word| word.to_le_bytes()));
    }
    let length = record.len() as u32;
    record[20..24].copy_from_slice(&length.to_le_bytes());
    record
}

#[test]
fn afids_follow_amd_smis_reference_decoder_and_descriptor_order() {
    // Register examples from AMD SMI 26.2.2 src/ras-decode/main.c. The reference returns 25 for the fatal
    // HBM error, 24 for the corrected HBM error, and 8 for the first four boot messages.
    let record = record(&[
        (CRASH_DUMP, 1, &HBM_FATAL),
        (PROCESSOR, 1, &HBM_CORRECTED),
        ([0; 16], 1, &HBM_FATAL),
        (CRASH_DUMP, 9, &BOOT_MESSAGES),
        (NONSTANDARD, 1, &HBM_CORRECTED),
    ]);
    assert_eq!(afids(&record).unwrap().collect::<Vec<_>>(), [25, 24, 8, 24]);
    // Neither the file buffer nor the record's section needs to be word-aligned.
    let mut shifted = vec![0];
    shifted.extend(record);
    assert_eq!(afids(&shifted[1..]).unwrap().collect::<Vec<_>>(), [25, 24, 8, 24]);
}

#[test]
fn malformed_headers_and_descriptors_are_reported() {
    let mut record = record(&[(CRASH_DUMP, 1, &HBM_FATAL)]);
    for size in [0, 4, HEADER - 1, record.len() - 1] {
        assert_eq!(afids(&record[..size]).err(), Some(AMDSMI_STATUS_UNEXPECTED_SIZE));
    }
    record[0] = b'X';
    assert_eq!(afids(&record).err(), Some(AMDSMI_STATUS_UNEXPECTED_DATA));
    record[0] = b'C';
    record[10..12].copy_from_slice(&u16::MAX.to_le_bytes());
    assert_eq!(afids(&record).err(), Some(AMDSMI_STATUS_UNEXPECTED_SIZE));
}

#[test]
fn malformed_sections_do_not_hide_valid_ids() {
    let mut record = record(&[
        (PROCESSOR, 1, &HBM_CORRECTED[..15]),
        (CRASH_DUMP, 1, &HBM_FATAL),
        (NONSTANDARD, 1, &HBM_CORRECTED),
        (CRASH_DUMP, 1, &HBM_FATAL),
        (CRASH_DUMP, 1, &HBM_FATAL),
    ]);
    // Make one descriptor point into the table, another exceed the record and a third report mismatched counts.
    let second = HEADER + DESCRIPTOR;
    record[second..][..4].copy_from_slice(&(HEADER as u32).to_le_bytes());
    let third_offset = word(&record, HEADER + 2 * DESCRIPTOR) as usize;
    record[third_offset] = 8;
    let fourth = HEADER + 3 * DESCRIPTOR;
    record[fourth + 4..][..4].copy_from_slice(&u32::MAX.to_le_bytes());
    assert_eq!(afids(&record).unwrap().collect::<Vec<_>>(), [25]);
}

#[test]
fn cper_capture_preserves_records_and_continues_after_short_output() {
    let severity = offset_of!(amdsmi_cper_hdr_t, error_severity);
    let mut fatal = record(&[(CRASH_DUMP, 1, &HBM_FATAL)]);
    fatal[severity..][..4].copy_from_slice(&1u32.to_le_bytes());
    let mut corrected = record(&[(PROCESSOR, 1, &HBM_CORRECTED)]);
    corrected[severity..][..4].copy_from_slice(&2u32.to_le_bytes());
    let mut later_fatal = fatal.clone();
    *later_fatal.last_mut().unwrap() ^= 1;
    let snapshot = [&fatal[..], &corrected[..], &later_fatal[..]].concat();
    let mut output = vec![MaybeUninit::uninit(); fatal.len()];
    let mut headers = [MaybeUninit::uninit(); 1];
    let (mut cursor, mut bytes, mut count) = (0, 0, 0);
    assert_eq!(
        copy_records(
            &snapshot,
            1 << 1,
            &mut output[..fatal.len() - 1],
            &mut headers,
            &mut cursor,
            &mut bytes,
            &mut count
        ),
        Err(AMDSMI_STATUS_OUT_OF_RESOURCES)
    );
    assert_eq!((cursor, bytes, count), (0, 0, 0));
    for (position, expected, status) in [(1, fatal, Err(AMDSMI_STATUS_MORE_DATA)), (2, later_fatal, Ok(()))] {
        (bytes, count) = (0, 0);
        assert_eq!(
            copy_records(&snapshot, 1 << 1, &mut output, &mut headers, &mut cursor, &mut bytes, &mut count),
            status
        );
        assert_eq!((cursor, bytes, count), (position, expected.len(), 1));
        // SAFETY: a whole record and one header pointer were written.
        let actual: &[u8] = unsafe { std::slice::from_raw_parts(output.as_ptr().cast(), bytes) };
        assert_eq!(actual, expected);
        assert_eq!(unsafe { headers[0].assume_init() }, output.as_mut_ptr().cast());
    }
}
