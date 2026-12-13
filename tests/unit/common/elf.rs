/// An ELF64 host object containing the requested sections, including duplicate names.
pub fn host_elf(sections: &[(&str, u32, &[u8])]) -> Vec<u8> {
    let mut host = vec![0; 64];
    host[..7].copy_from_slice(b"\x7fELF\x02\x01\x01");
    host[16..18].copy_from_slice(&object::elf::ET_REL.to_le_bytes());
    host[18..20].copy_from_slice(&object::elf::EM_X86_64.to_le_bytes());
    host[20..24].copy_from_slice(&1u32.to_le_bytes());
    host[52..54].copy_from_slice(&64u16.to_le_bytes());
    host[58..60].copy_from_slice(&64u16.to_le_bytes());
    host[60..62].copy_from_slice(&((sections.len() + 2) as u16).to_le_bytes());
    host[62..64].copy_from_slice(&1u16.to_le_bytes());

    let mut strings = b"\0.shstrtab\0".to_vec();
    let mut headers = vec![[0u8; 64]];
    let section_header = |name: u32, kind: u32, offset: usize, len: usize| {
        let mut header = [0; 64];
        header[..4].copy_from_slice(&name.to_le_bytes());
        header[4..8].copy_from_slice(&kind.to_le_bytes());
        header[24..32].copy_from_slice(&(offset as u64).to_le_bytes());
        header[32..40].copy_from_slice(&(len as u64).to_le_bytes());
        header[48..56].copy_from_slice(&8u64.to_le_bytes());
        header
    };
    headers.push([0; 64]);
    for &(name, kind, data) in sections {
        headers.push(section_header(strings.len() as u32, kind, host.len(), data.len()));
        strings.extend_from_slice(name.as_bytes());
        strings.push(0);
        host.extend_from_slice(data);
        host.resize(host.len().next_multiple_of(8), 0);
    }
    headers[1] = section_header(1, object::elf::SHT_STRTAB, host.len(), strings.len());
    host.extend(strings);
    host.resize(host.len().next_multiple_of(8), 0);
    let shoff = host.len() as u64;
    host[40..48].copy_from_slice(&shoff.to_le_bytes());
    host.extend(headers.into_iter().flatten());
    host
}
