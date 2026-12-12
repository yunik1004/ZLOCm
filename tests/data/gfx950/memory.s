
/data/gfx950/memory.co:	file format elf64-amdgpu

Disassembly of section .text:

0000000000008b00 <ds_rsub_rtn_u32>:
	s_load_dwordx4 s[4:7], s[0:1], 0x0                         // 000000008B00: C00A0100 00000000
	s_load_dwordx2 s[2:3], s[0:1], 0x10                        // 000000008B08: C0060080 00000010
	v_lshlrev_b32_e32 v1, 2, v0                                // 000000008B10: 24020082
	v_lshlrev_b32_e32 v0, 3, v0                                // 000000008B14: 24000083
	s_waitcnt lgkmcnt(0)                                       // 000000008B18: BF8CC07F
	global_load_dword v2, v1, s[6:7]                           // 000000008B1C: DC508000 02060001
	s_waitcnt vmcnt(0)                                         // 000000008B24: BF8C0F70
	ds_write_b32 v1, v2                                        // 000000008B28: D81A0000 00000201
	s_waitcnt lgkmcnt(0)                                       // 000000008B30: BF8CC07F
	s_barrier                                                  // 000000008B34: BF8A0000
	global_load_dword v3, v1, s[2:3]                           // 000000008B38: DC508000 03020001
	global_load_dword v4, v1, s[2:3] offset:1024               // 000000008B40: DC508400 04020001
	v_mov_b32_e32 v2, 0xdeadbeef                               // 000000008B48: 7E0402FF DEADBEEF
	s_waitcnt vmcnt(0)                                         // 000000008B50: BF8C0F70
	ds_rsub_rtn_u32 v2, v1, v3                                 // 000000008B54: D8440000 02000301
	s_waitcnt lgkmcnt(0)                                       // 000000008B5C: BF8CC07F
	s_barrier                                                  // 000000008B60: BF8A0000
	ds_read_b32 v3, v1                                         // 000000008B64: D86C0000 03000001
	s_waitcnt lgkmcnt(0)                                       // 000000008B6C: BF8CC07F
	global_store_dwordx2 v0, v[2:3], s[4:5]                    // 000000008B70: DC748000 00040200
	s_endpgm                                                   // 000000008B78: BF810000
	s_nop 0                                                    // 000000008B7C: BF800000
	s_nop 0                                                    // 000000008B80: BF800000
	s_nop 0                                                    // 000000008B84: BF800000
	s_nop 0                                                    // 000000008B88: BF800000
	s_nop 0                                                    // 000000008B8C: BF800000
	s_nop 0                                                    // 000000008B90: BF800000
	s_nop 0                                                    // 000000008B94: BF800000
	s_nop 0                                                    // 000000008B98: BF800000
	s_nop 0                                                    // 000000008B9C: BF800000
	s_nop 0                                                    // 000000008BA0: BF800000
	s_nop 0                                                    // 000000008BA4: BF800000
	s_nop 0                                                    // 000000008BA8: BF800000
	s_nop 0                                                    // 000000008BAC: BF800000
	s_nop 0                                                    // 000000008BB0: BF800000
	s_nop 0                                                    // 000000008BB4: BF800000
	s_nop 0                                                    // 000000008BB8: BF800000
	s_nop 0                                                    // 000000008BBC: BF800000
	s_nop 0                                                    // 000000008BC0: BF800000
	s_nop 0                                                    // 000000008BC4: BF800000
	s_nop 0                                                    // 000000008BC8: BF800000
	s_nop 0                                                    // 000000008BCC: BF800000
	s_nop 0                                                    // 000000008BD0: BF800000
	s_nop 0                                                    // 000000008BD4: BF800000
	s_nop 0                                                    // 000000008BD8: BF800000
	s_nop 0                                                    // 000000008BDC: BF800000
	s_nop 0                                                    // 000000008BE0: BF800000
	s_nop 0                                                    // 000000008BE4: BF800000
	s_nop 0                                                    // 000000008BE8: BF800000
	s_nop 0                                                    // 000000008BEC: BF800000
	s_nop 0                                                    // 000000008BF0: BF800000
	s_nop 0                                                    // 000000008BF4: BF800000
	s_nop 0                                                    // 000000008BF8: BF800000
	s_nop 0                                                    // 000000008BFC: BF800000

0000000000008c00 <ds_rsub_u32>:
	s_load_dwordx4 s[4:7], s[0:1], 0x0                         // 000000008C00: C00A0100 00000000
	s_load_dwordx2 s[2:3], s[0:1], 0x10                        // 000000008C08: C0060080 00000010
	v_lshlrev_b32_e32 v1, 2, v0                                // 000000008C10: 24020082
	v_lshlrev_b32_e32 v0, 3, v0                                // 000000008C14: 24000083
	s_waitcnt lgkmcnt(0)                                       // 000000008C18: BF8CC07F
	global_load_dword v2, v1, s[6:7]                           // 000000008C1C: DC508000 02060001
	s_waitcnt vmcnt(0)                                         // 000000008C24: BF8C0F70
	ds_write_b32 v1, v2                                        // 000000008C28: D81A0000 00000201
	s_waitcnt lgkmcnt(0)                                       // 000000008C30: BF8CC07F
	s_barrier                                                  // 000000008C34: BF8A0000
	global_load_dword v3, v1, s[2:3]                           // 000000008C38: DC508000 03020001
	global_load_dword v4, v1, s[2:3] offset:1024               // 000000008C40: DC508400 04020001
	v_mov_b32_e32 v2, 0xdeadbeef                               // 000000008C48: 7E0402FF DEADBEEF
	s_waitcnt vmcnt(0)                                         // 000000008C50: BF8C0F70
	ds_rsub_u32 v1, v3                                         // 000000008C54: D8040000 00000301
	s_waitcnt lgkmcnt(0)                                       // 000000008C5C: BF8CC07F
	s_barrier                                                  // 000000008C60: BF8A0000
	ds_read_b32 v3, v1                                         // 000000008C64: D86C0000 03000001
	s_waitcnt lgkmcnt(0)                                       // 000000008C6C: BF8CC07F
	global_store_dwordx2 v0, v[2:3], s[4:5]                    // 000000008C70: DC748000 00040200
	s_endpgm                                                   // 000000008C78: BF810000
	s_nop 0                                                    // 000000008C7C: BF800000
	s_nop 0                                                    // 000000008C80: BF800000
	s_nop 0                                                    // 000000008C84: BF800000
	s_nop 0                                                    // 000000008C88: BF800000
	s_nop 0                                                    // 000000008C8C: BF800000
	s_nop 0                                                    // 000000008C90: BF800000
	s_nop 0                                                    // 000000008C94: BF800000
	s_nop 0                                                    // 000000008C98: BF800000
	s_nop 0                                                    // 000000008C9C: BF800000
	s_nop 0                                                    // 000000008CA0: BF800000
	s_nop 0                                                    // 000000008CA4: BF800000
	s_nop 0                                                    // 000000008CA8: BF800000
	s_nop 0                                                    // 000000008CAC: BF800000
	s_nop 0                                                    // 000000008CB0: BF800000
	s_nop 0                                                    // 000000008CB4: BF800000
	s_nop 0                                                    // 000000008CB8: BF800000
	s_nop 0                                                    // 000000008CBC: BF800000
	s_nop 0                                                    // 000000008CC0: BF800000
	s_nop 0                                                    // 000000008CC4: BF800000
	s_nop 0                                                    // 000000008CC8: BF800000
	s_nop 0                                                    // 000000008CCC: BF800000
	s_nop 0                                                    // 000000008CD0: BF800000
	s_nop 0                                                    // 000000008CD4: BF800000
	s_nop 0                                                    // 000000008CD8: BF800000
	s_nop 0                                                    // 000000008CDC: BF800000
	s_nop 0                                                    // 000000008CE0: BF800000
	s_nop 0                                                    // 000000008CE4: BF800000
	s_nop 0                                                    // 000000008CE8: BF800000
	s_nop 0                                                    // 000000008CEC: BF800000
	s_nop 0                                                    // 000000008CF0: BF800000
	s_nop 0                                                    // 000000008CF4: BF800000
	s_nop 0                                                    // 000000008CF8: BF800000
	s_nop 0                                                    // 000000008CFC: BF800000

0000000000008d00 <ds_mskor_rtn_b32>:
	s_load_dwordx4 s[4:7], s[0:1], 0x0                         // 000000008D00: C00A0100 00000000
	s_load_dwordx2 s[2:3], s[0:1], 0x10                        // 000000008D08: C0060080 00000010
	v_lshlrev_b32_e32 v1, 2, v0                                // 000000008D10: 24020082
	v_lshlrev_b32_e32 v0, 3, v0                                // 000000008D14: 24000083
	s_waitcnt lgkmcnt(0)                                       // 000000008D18: BF8CC07F
	global_load_dword v2, v1, s[6:7]                           // 000000008D1C: DC508000 02060001
	s_waitcnt vmcnt(0)                                         // 000000008D24: BF8C0F70
	ds_write_b32 v1, v2                                        // 000000008D28: D81A0000 00000201
	s_waitcnt lgkmcnt(0)                                       // 000000008D30: BF8CC07F
	s_barrier                                                  // 000000008D34: BF8A0000
	global_load_dword v3, v1, s[2:3]                           // 000000008D38: DC508000 03020001
	global_load_dword v4, v1, s[2:3] offset:1024               // 000000008D40: DC508400 04020001
	v_mov_b32_e32 v2, 0xdeadbeef                               // 000000008D48: 7E0402FF DEADBEEF
	s_waitcnt vmcnt(0)                                         // 000000008D50: BF8C0F70
	ds_mskor_rtn_b32 v2, v1, v3, v4                            // 000000008D54: D8580000 02040301
	s_waitcnt lgkmcnt(0)                                       // 000000008D5C: BF8CC07F
	s_barrier                                                  // 000000008D60: BF8A0000
	ds_read_b32 v3, v1                                         // 000000008D64: D86C0000 03000001
	s_waitcnt lgkmcnt(0)                                       // 000000008D6C: BF8CC07F
	global_store_dwordx2 v0, v[2:3], s[4:5]                    // 000000008D70: DC748000 00040200
	s_endpgm                                                   // 000000008D78: BF810000
	s_nop 0                                                    // 000000008D7C: BF800000
	s_nop 0                                                    // 000000008D80: BF800000
	s_nop 0                                                    // 000000008D84: BF800000
	s_nop 0                                                    // 000000008D88: BF800000
	s_nop 0                                                    // 000000008D8C: BF800000
	s_nop 0                                                    // 000000008D90: BF800000
	s_nop 0                                                    // 000000008D94: BF800000
	s_nop 0                                                    // 000000008D98: BF800000
	s_nop 0                                                    // 000000008D9C: BF800000
	s_nop 0                                                    // 000000008DA0: BF800000
	s_nop 0                                                    // 000000008DA4: BF800000
	s_nop 0                                                    // 000000008DA8: BF800000
	s_nop 0                                                    // 000000008DAC: BF800000
	s_nop 0                                                    // 000000008DB0: BF800000
	s_nop 0                                                    // 000000008DB4: BF800000
	s_nop 0                                                    // 000000008DB8: BF800000
	s_nop 0                                                    // 000000008DBC: BF800000
	s_nop 0                                                    // 000000008DC0: BF800000
	s_nop 0                                                    // 000000008DC4: BF800000
	s_nop 0                                                    // 000000008DC8: BF800000
	s_nop 0                                                    // 000000008DCC: BF800000
	s_nop 0                                                    // 000000008DD0: BF800000
	s_nop 0                                                    // 000000008DD4: BF800000
	s_nop 0                                                    // 000000008DD8: BF800000
	s_nop 0                                                    // 000000008DDC: BF800000
	s_nop 0                                                    // 000000008DE0: BF800000
	s_nop 0                                                    // 000000008DE4: BF800000
	s_nop 0                                                    // 000000008DE8: BF800000
	s_nop 0                                                    // 000000008DEC: BF800000
	s_nop 0                                                    // 000000008DF0: BF800000
	s_nop 0                                                    // 000000008DF4: BF800000
	s_nop 0                                                    // 000000008DF8: BF800000
	s_nop 0                                                    // 000000008DFC: BF800000

0000000000008e00 <ds_mskor_b32>:
	s_load_dwordx4 s[4:7], s[0:1], 0x0                         // 000000008E00: C00A0100 00000000
	s_load_dwordx2 s[2:3], s[0:1], 0x10                        // 000000008E08: C0060080 00000010
	v_lshlrev_b32_e32 v1, 2, v0                                // 000000008E10: 24020082
	v_lshlrev_b32_e32 v0, 3, v0                                // 000000008E14: 24000083
	s_waitcnt lgkmcnt(0)                                       // 000000008E18: BF8CC07F
	global_load_dword v2, v1, s[6:7]                           // 000000008E1C: DC508000 02060001
	s_waitcnt vmcnt(0)                                         // 000000008E24: BF8C0F70
	ds_write_b32 v1, v2                                        // 000000008E28: D81A0000 00000201
	s_waitcnt lgkmcnt(0)                                       // 000000008E30: BF8CC07F
	s_barrier                                                  // 000000008E34: BF8A0000
	global_load_dword v3, v1, s[2:3]                           // 000000008E38: DC508000 03020001
	global_load_dword v4, v1, s[2:3] offset:1024               // 000000008E40: DC508400 04020001
	v_mov_b32_e32 v2, 0xdeadbeef                               // 000000008E48: 7E0402FF DEADBEEF
	s_waitcnt vmcnt(0)                                         // 000000008E50: BF8C0F70
	ds_mskor_b32 v1, v3, v4                                    // 000000008E54: D8180000 00040301
	s_waitcnt lgkmcnt(0)                                       // 000000008E5C: BF8CC07F
	s_barrier                                                  // 000000008E60: BF8A0000
	ds_read_b32 v3, v1                                         // 000000008E64: D86C0000 03000001
	s_waitcnt lgkmcnt(0)                                       // 000000008E6C: BF8CC07F
	global_store_dwordx2 v0, v[2:3], s[4:5]                    // 000000008E70: DC748000 00040200
	s_endpgm                                                   // 000000008E78: BF810000
	s_nop 0                                                    // 000000008E7C: BF800000
	s_nop 0                                                    // 000000008E80: BF800000
	s_nop 0                                                    // 000000008E84: BF800000
	s_nop 0                                                    // 000000008E88: BF800000
	s_nop 0                                                    // 000000008E8C: BF800000
	s_nop 0                                                    // 000000008E90: BF800000
	s_nop 0                                                    // 000000008E94: BF800000
	s_nop 0                                                    // 000000008E98: BF800000
	s_nop 0                                                    // 000000008E9C: BF800000
	s_nop 0                                                    // 000000008EA0: BF800000
	s_nop 0                                                    // 000000008EA4: BF800000
	s_nop 0                                                    // 000000008EA8: BF800000
	s_nop 0                                                    // 000000008EAC: BF800000
	s_nop 0                                                    // 000000008EB0: BF800000
	s_nop 0                                                    // 000000008EB4: BF800000
	s_nop 0                                                    // 000000008EB8: BF800000
	s_nop 0                                                    // 000000008EBC: BF800000
	s_nop 0                                                    // 000000008EC0: BF800000
	s_nop 0                                                    // 000000008EC4: BF800000
	s_nop 0                                                    // 000000008EC8: BF800000
	s_nop 0                                                    // 000000008ECC: BF800000
	s_nop 0                                                    // 000000008ED0: BF800000
	s_nop 0                                                    // 000000008ED4: BF800000
	s_nop 0                                                    // 000000008ED8: BF800000
	s_nop 0                                                    // 000000008EDC: BF800000
	s_nop 0                                                    // 000000008EE0: BF800000
	s_nop 0                                                    // 000000008EE4: BF800000
	s_nop 0                                                    // 000000008EE8: BF800000
	s_nop 0                                                    // 000000008EEC: BF800000
	s_nop 0                                                    // 000000008EF0: BF800000
	s_nop 0                                                    // 000000008EF4: BF800000
	s_nop 0                                                    // 000000008EF8: BF800000
	s_nop 0                                                    // 000000008EFC: BF800000

0000000000008f00 <ds_min_rtn_f32>:
	s_load_dwordx4 s[4:7], s[0:1], 0x0                         // 000000008F00: C00A0100 00000000
	s_load_dwordx2 s[2:3], s[0:1], 0x10                        // 000000008F08: C0060080 00000010
	v_lshlrev_b32_e32 v1, 2, v0                                // 000000008F10: 24020082
	v_lshlrev_b32_e32 v0, 3, v0                                // 000000008F14: 24000083
	s_waitcnt lgkmcnt(0)                                       // 000000008F18: BF8CC07F
	global_load_dword v2, v1, s[6:7]                           // 000000008F1C: DC508000 02060001
	s_waitcnt vmcnt(0)                                         // 000000008F24: BF8C0F70
	ds_write_b32 v1, v2                                        // 000000008F28: D81A0000 00000201
	s_waitcnt lgkmcnt(0)                                       // 000000008F30: BF8CC07F
	s_barrier                                                  // 000000008F34: BF8A0000
	global_load_dword v3, v1, s[2:3]                           // 000000008F38: DC508000 03020001
	global_load_dword v4, v1, s[2:3] offset:1024               // 000000008F40: DC508400 04020001
	v_mov_b32_e32 v2, 0xdeadbeef                               // 000000008F48: 7E0402FF DEADBEEF
	s_waitcnt vmcnt(0)                                         // 000000008F50: BF8C0F70
	ds_min_rtn_f32 v2, v1, v3                                  // 000000008F54: D8640000 02000301
	s_waitcnt lgkmcnt(0)                                       // 000000008F5C: BF8CC07F
	s_barrier                                                  // 000000008F60: BF8A0000
	ds_read_b32 v3, v1                                         // 000000008F64: D86C0000 03000001
	s_waitcnt lgkmcnt(0)                                       // 000000008F6C: BF8CC07F
	global_store_dwordx2 v0, v[2:3], s[4:5]                    // 000000008F70: DC748000 00040200
	s_endpgm                                                   // 000000008F78: BF810000
	s_nop 0                                                    // 000000008F7C: BF800000
	s_nop 0                                                    // 000000008F80: BF800000
	s_nop 0                                                    // 000000008F84: BF800000
	s_nop 0                                                    // 000000008F88: BF800000
	s_nop 0                                                    // 000000008F8C: BF800000
	s_nop 0                                                    // 000000008F90: BF800000
	s_nop 0                                                    // 000000008F94: BF800000
	s_nop 0                                                    // 000000008F98: BF800000
	s_nop 0                                                    // 000000008F9C: BF800000
	s_nop 0                                                    // 000000008FA0: BF800000
	s_nop 0                                                    // 000000008FA4: BF800000
	s_nop 0                                                    // 000000008FA8: BF800000
	s_nop 0                                                    // 000000008FAC: BF800000
	s_nop 0                                                    // 000000008FB0: BF800000
	s_nop 0                                                    // 000000008FB4: BF800000
	s_nop 0                                                    // 000000008FB8: BF800000
	s_nop 0                                                    // 000000008FBC: BF800000
	s_nop 0                                                    // 000000008FC0: BF800000
	s_nop 0                                                    // 000000008FC4: BF800000
	s_nop 0                                                    // 000000008FC8: BF800000
	s_nop 0                                                    // 000000008FCC: BF800000
	s_nop 0                                                    // 000000008FD0: BF800000
	s_nop 0                                                    // 000000008FD4: BF800000
	s_nop 0                                                    // 000000008FD8: BF800000
	s_nop 0                                                    // 000000008FDC: BF800000
	s_nop 0                                                    // 000000008FE0: BF800000
	s_nop 0                                                    // 000000008FE4: BF800000
	s_nop 0                                                    // 000000008FE8: BF800000
	s_nop 0                                                    // 000000008FEC: BF800000
	s_nop 0                                                    // 000000008FF0: BF800000
	s_nop 0                                                    // 000000008FF4: BF800000
	s_nop 0                                                    // 000000008FF8: BF800000
	s_nop 0                                                    // 000000008FFC: BF800000

0000000000009000 <ds_max_rtn_f32>:
	s_load_dwordx4 s[4:7], s[0:1], 0x0                         // 000000009000: C00A0100 00000000
	s_load_dwordx2 s[2:3], s[0:1], 0x10                        // 000000009008: C0060080 00000010
	v_lshlrev_b32_e32 v1, 2, v0                                // 000000009010: 24020082
	v_lshlrev_b32_e32 v0, 3, v0                                // 000000009014: 24000083
	s_waitcnt lgkmcnt(0)                                       // 000000009018: BF8CC07F
	global_load_dword v2, v1, s[6:7]                           // 00000000901C: DC508000 02060001
	s_waitcnt vmcnt(0)                                         // 000000009024: BF8C0F70
	ds_write_b32 v1, v2                                        // 000000009028: D81A0000 00000201
	s_waitcnt lgkmcnt(0)                                       // 000000009030: BF8CC07F
	s_barrier                                                  // 000000009034: BF8A0000
	global_load_dword v3, v1, s[2:3]                           // 000000009038: DC508000 03020001
	global_load_dword v4, v1, s[2:3] offset:1024               // 000000009040: DC508400 04020001
	v_mov_b32_e32 v2, 0xdeadbeef                               // 000000009048: 7E0402FF DEADBEEF
	s_waitcnt vmcnt(0)                                         // 000000009050: BF8C0F70
	ds_max_rtn_f32 v2, v1, v3                                  // 000000009054: D8660000 02000301
	s_waitcnt lgkmcnt(0)                                       // 00000000905C: BF8CC07F
	s_barrier                                                  // 000000009060: BF8A0000
	ds_read_b32 v3, v1                                         // 000000009064: D86C0000 03000001
	s_waitcnt lgkmcnt(0)                                       // 00000000906C: BF8CC07F
	global_store_dwordx2 v0, v[2:3], s[4:5]                    // 000000009070: DC748000 00040200
	s_endpgm                                                   // 000000009078: BF810000
	s_nop 0                                                    // 00000000907C: BF800000
	s_nop 0                                                    // 000000009080: BF800000
	s_nop 0                                                    // 000000009084: BF800000
	s_nop 0                                                    // 000000009088: BF800000
	s_nop 0                                                    // 00000000908C: BF800000
	s_nop 0                                                    // 000000009090: BF800000
	s_nop 0                                                    // 000000009094: BF800000
	s_nop 0                                                    // 000000009098: BF800000
	s_nop 0                                                    // 00000000909C: BF800000
	s_nop 0                                                    // 0000000090A0: BF800000
	s_nop 0                                                    // 0000000090A4: BF800000
	s_nop 0                                                    // 0000000090A8: BF800000
	s_nop 0                                                    // 0000000090AC: BF800000
	s_nop 0                                                    // 0000000090B0: BF800000
	s_nop 0                                                    // 0000000090B4: BF800000
	s_nop 0                                                    // 0000000090B8: BF800000
	s_nop 0                                                    // 0000000090BC: BF800000
	s_nop 0                                                    // 0000000090C0: BF800000
	s_nop 0                                                    // 0000000090C4: BF800000
	s_nop 0                                                    // 0000000090C8: BF800000
	s_nop 0                                                    // 0000000090CC: BF800000
	s_nop 0                                                    // 0000000090D0: BF800000
	s_nop 0                                                    // 0000000090D4: BF800000
	s_nop 0                                                    // 0000000090D8: BF800000
	s_nop 0                                                    // 0000000090DC: BF800000
	s_nop 0                                                    // 0000000090E0: BF800000
	s_nop 0                                                    // 0000000090E4: BF800000
	s_nop 0                                                    // 0000000090E8: BF800000
	s_nop 0                                                    // 0000000090EC: BF800000
	s_nop 0                                                    // 0000000090F0: BF800000
	s_nop 0                                                    // 0000000090F4: BF800000
	s_nop 0                                                    // 0000000090F8: BF800000
	s_nop 0                                                    // 0000000090FC: BF800000

0000000000009100 <ds_max_f32>:
	s_load_dwordx4 s[4:7], s[0:1], 0x0                         // 000000009100: C00A0100 00000000
	s_load_dwordx2 s[2:3], s[0:1], 0x10                        // 000000009108: C0060080 00000010
	v_lshlrev_b32_e32 v1, 2, v0                                // 000000009110: 24020082
	v_lshlrev_b32_e32 v0, 3, v0                                // 000000009114: 24000083
	s_waitcnt lgkmcnt(0)                                       // 000000009118: BF8CC07F
	global_load_dword v2, v1, s[6:7]                           // 00000000911C: DC508000 02060001
	s_waitcnt vmcnt(0)                                         // 000000009124: BF8C0F70
	ds_write_b32 v1, v2                                        // 000000009128: D81A0000 00000201
	s_waitcnt lgkmcnt(0)                                       // 000000009130: BF8CC07F
	s_barrier                                                  // 000000009134: BF8A0000
	global_load_dword v3, v1, s[2:3]                           // 000000009138: DC508000 03020001
	global_load_dword v4, v1, s[2:3] offset:1024               // 000000009140: DC508400 04020001
	v_mov_b32_e32 v2, 0xdeadbeef                               // 000000009148: 7E0402FF DEADBEEF
	s_waitcnt vmcnt(0)                                         // 000000009150: BF8C0F70
	ds_max_f32 v1, v3                                          // 000000009154: D8260000 00000301
	s_waitcnt lgkmcnt(0)                                       // 00000000915C: BF8CC07F
	s_barrier                                                  // 000000009160: BF8A0000
	ds_read_b32 v3, v1                                         // 000000009164: D86C0000 03000001
	s_waitcnt lgkmcnt(0)                                       // 00000000916C: BF8CC07F
	global_store_dwordx2 v0, v[2:3], s[4:5]                    // 000000009170: DC748000 00040200
	s_endpgm                                                   // 000000009178: BF810000
	s_nop 0                                                    // 00000000917C: BF800000
	s_nop 0                                                    // 000000009180: BF800000
	s_nop 0                                                    // 000000009184: BF800000
	s_nop 0                                                    // 000000009188: BF800000
	s_nop 0                                                    // 00000000918C: BF800000
	s_nop 0                                                    // 000000009190: BF800000
	s_nop 0                                                    // 000000009194: BF800000
	s_nop 0                                                    // 000000009198: BF800000
	s_nop 0                                                    // 00000000919C: BF800000
	s_nop 0                                                    // 0000000091A0: BF800000
	s_nop 0                                                    // 0000000091A4: BF800000
	s_nop 0                                                    // 0000000091A8: BF800000
	s_nop 0                                                    // 0000000091AC: BF800000
	s_nop 0                                                    // 0000000091B0: BF800000
	s_nop 0                                                    // 0000000091B4: BF800000
	s_nop 0                                                    // 0000000091B8: BF800000
	s_nop 0                                                    // 0000000091BC: BF800000
	s_nop 0                                                    // 0000000091C0: BF800000
	s_nop 0                                                    // 0000000091C4: BF800000
	s_nop 0                                                    // 0000000091C8: BF800000
	s_nop 0                                                    // 0000000091CC: BF800000
	s_nop 0                                                    // 0000000091D0: BF800000
	s_nop 0                                                    // 0000000091D4: BF800000
	s_nop 0                                                    // 0000000091D8: BF800000
	s_nop 0                                                    // 0000000091DC: BF800000
	s_nop 0                                                    // 0000000091E0: BF800000
	s_nop 0                                                    // 0000000091E4: BF800000
	s_nop 0                                                    // 0000000091E8: BF800000
	s_nop 0                                                    // 0000000091EC: BF800000
	s_nop 0                                                    // 0000000091F0: BF800000
	s_nop 0                                                    // 0000000091F4: BF800000
	s_nop 0                                                    // 0000000091F8: BF800000
	s_nop 0                                                    // 0000000091FC: BF800000

0000000000009200 <ds_pk_add_rtn_f16>:
	s_load_dwordx4 s[4:7], s[0:1], 0x0                         // 000000009200: C00A0100 00000000
	s_load_dwordx2 s[2:3], s[0:1], 0x10                        // 000000009208: C0060080 00000010
	v_lshlrev_b32_e32 v1, 2, v0                                // 000000009210: 24020082
	v_lshlrev_b32_e32 v0, 3, v0                                // 000000009214: 24000083
	s_waitcnt lgkmcnt(0)                                       // 000000009218: BF8CC07F
	global_load_dword v2, v1, s[6:7]                           // 00000000921C: DC508000 02060001
	s_waitcnt vmcnt(0)                                         // 000000009224: BF8C0F70
	ds_write_b32 v1, v2                                        // 000000009228: D81A0000 00000201
	s_waitcnt lgkmcnt(0)                                       // 000000009230: BF8CC07F
	s_barrier                                                  // 000000009234: BF8A0000
	global_load_dword v3, v1, s[2:3]                           // 000000009238: DC508000 03020001
	global_load_dword v4, v1, s[2:3] offset:1024               // 000000009240: DC508400 04020001
	v_mov_b32_e32 v2, 0xdeadbeef                               // 000000009248: 7E0402FF DEADBEEF
	s_waitcnt vmcnt(0)                                         // 000000009250: BF8C0F70
	ds_pk_add_rtn_f16 v2, v1, v3                               // 000000009254: D96E0000 02000301
	s_waitcnt lgkmcnt(0)                                       // 00000000925C: BF8CC07F
	s_barrier                                                  // 000000009260: BF8A0000
	ds_read_b32 v3, v1                                         // 000000009264: D86C0000 03000001
	s_waitcnt lgkmcnt(0)                                       // 00000000926C: BF8CC07F
	global_store_dwordx2 v0, v[2:3], s[4:5]                    // 000000009270: DC748000 00040200
	s_endpgm                                                   // 000000009278: BF810000
	s_nop 0                                                    // 00000000927C: BF800000
	s_nop 0                                                    // 000000009280: BF800000
	s_nop 0                                                    // 000000009284: BF800000
	s_nop 0                                                    // 000000009288: BF800000
	s_nop 0                                                    // 00000000928C: BF800000
	s_nop 0                                                    // 000000009290: BF800000
	s_nop 0                                                    // 000000009294: BF800000
	s_nop 0                                                    // 000000009298: BF800000
	s_nop 0                                                    // 00000000929C: BF800000
	s_nop 0                                                    // 0000000092A0: BF800000
	s_nop 0                                                    // 0000000092A4: BF800000
	s_nop 0                                                    // 0000000092A8: BF800000
	s_nop 0                                                    // 0000000092AC: BF800000
	s_nop 0                                                    // 0000000092B0: BF800000
	s_nop 0                                                    // 0000000092B4: BF800000
	s_nop 0                                                    // 0000000092B8: BF800000
	s_nop 0                                                    // 0000000092BC: BF800000
	s_nop 0                                                    // 0000000092C0: BF800000
	s_nop 0                                                    // 0000000092C4: BF800000
	s_nop 0                                                    // 0000000092C8: BF800000
	s_nop 0                                                    // 0000000092CC: BF800000
	s_nop 0                                                    // 0000000092D0: BF800000
	s_nop 0                                                    // 0000000092D4: BF800000
	s_nop 0                                                    // 0000000092D8: BF800000
	s_nop 0                                                    // 0000000092DC: BF800000
	s_nop 0                                                    // 0000000092E0: BF800000
	s_nop 0                                                    // 0000000092E4: BF800000
	s_nop 0                                                    // 0000000092E8: BF800000
	s_nop 0                                                    // 0000000092EC: BF800000
	s_nop 0                                                    // 0000000092F0: BF800000
	s_nop 0                                                    // 0000000092F4: BF800000
	s_nop 0                                                    // 0000000092F8: BF800000
	s_nop 0                                                    // 0000000092FC: BF800000

0000000000009300 <ds_pk_add_bf16>:
	s_load_dwordx4 s[4:7], s[0:1], 0x0                         // 000000009300: C00A0100 00000000
	s_load_dwordx2 s[2:3], s[0:1], 0x10                        // 000000009308: C0060080 00000010
	v_lshlrev_b32_e32 v1, 2, v0                                // 000000009310: 24020082
	v_lshlrev_b32_e32 v0, 3, v0                                // 000000009314: 24000083
	s_waitcnt lgkmcnt(0)                                       // 000000009318: BF8CC07F
	global_load_dword v2, v1, s[6:7]                           // 00000000931C: DC508000 02060001
	s_waitcnt vmcnt(0)                                         // 000000009324: BF8C0F70
	ds_write_b32 v1, v2                                        // 000000009328: D81A0000 00000201
	s_waitcnt lgkmcnt(0)                                       // 000000009330: BF8CC07F
	s_barrier                                                  // 000000009334: BF8A0000
	global_load_dword v3, v1, s[2:3]                           // 000000009338: DC508000 03020001
	global_load_dword v4, v1, s[2:3] offset:1024               // 000000009340: DC508400 04020001
	v_mov_b32_e32 v2, 0xdeadbeef                               // 000000009348: 7E0402FF DEADBEEF
	s_waitcnt vmcnt(0)                                         // 000000009350: BF8C0F70
	ds_pk_add_bf16 v1, v3                                      // 000000009354: D8300000 00000301
	s_waitcnt lgkmcnt(0)                                       // 00000000935C: BF8CC07F
	s_barrier                                                  // 000000009360: BF8A0000
	ds_read_b32 v3, v1                                         // 000000009364: D86C0000 03000001
	s_waitcnt lgkmcnt(0)                                       // 00000000936C: BF8CC07F
	global_store_dwordx2 v0, v[2:3], s[4:5]                    // 000000009370: DC748000 00040200
	s_endpgm                                                   // 000000009378: BF810000
	s_nop 0                                                    // 00000000937C: BF800000
	s_nop 0                                                    // 000000009380: BF800000
	s_nop 0                                                    // 000000009384: BF800000
	s_nop 0                                                    // 000000009388: BF800000
	s_nop 0                                                    // 00000000938C: BF800000
	s_nop 0                                                    // 000000009390: BF800000
	s_nop 0                                                    // 000000009394: BF800000
	s_nop 0                                                    // 000000009398: BF800000
	s_nop 0                                                    // 00000000939C: BF800000
	s_nop 0                                                    // 0000000093A0: BF800000
	s_nop 0                                                    // 0000000093A4: BF800000
	s_nop 0                                                    // 0000000093A8: BF800000
	s_nop 0                                                    // 0000000093AC: BF800000
	s_nop 0                                                    // 0000000093B0: BF800000
	s_nop 0                                                    // 0000000093B4: BF800000
	s_nop 0                                                    // 0000000093B8: BF800000
	s_nop 0                                                    // 0000000093BC: BF800000
	s_nop 0                                                    // 0000000093C0: BF800000
	s_nop 0                                                    // 0000000093C4: BF800000
	s_nop 0                                                    // 0000000093C8: BF800000
	s_nop 0                                                    // 0000000093CC: BF800000
	s_nop 0                                                    // 0000000093D0: BF800000
	s_nop 0                                                    // 0000000093D4: BF800000
	s_nop 0                                                    // 0000000093D8: BF800000
	s_nop 0                                                    // 0000000093DC: BF800000
	s_nop 0                                                    // 0000000093E0: BF800000
	s_nop 0                                                    // 0000000093E4: BF800000
	s_nop 0                                                    // 0000000093E8: BF800000
	s_nop 0                                                    // 0000000093EC: BF800000
	s_nop 0                                                    // 0000000093F0: BF800000
	s_nop 0                                                    // 0000000093F4: BF800000
	s_nop 0                                                    // 0000000093F8: BF800000
	s_nop 0                                                    // 0000000093FC: BF800000

0000000000009400 <ds_pk_add_rtn_bf16>:
	s_load_dwordx4 s[4:7], s[0:1], 0x0                         // 000000009400: C00A0100 00000000
	s_load_dwordx2 s[2:3], s[0:1], 0x10                        // 000000009408: C0060080 00000010
	v_lshlrev_b32_e32 v1, 2, v0                                // 000000009410: 24020082
	v_lshlrev_b32_e32 v0, 3, v0                                // 000000009414: 24000083
	s_waitcnt lgkmcnt(0)                                       // 000000009418: BF8CC07F
	global_load_dword v2, v1, s[6:7]                           // 00000000941C: DC508000 02060001
	s_waitcnt vmcnt(0)                                         // 000000009424: BF8C0F70
	ds_write_b32 v1, v2                                        // 000000009428: D81A0000 00000201
	s_waitcnt lgkmcnt(0)                                       // 000000009430: BF8CC07F
	s_barrier                                                  // 000000009434: BF8A0000
	global_load_dword v3, v1, s[2:3]                           // 000000009438: DC508000 03020001
	global_load_dword v4, v1, s[2:3] offset:1024               // 000000009440: DC508400 04020001
	v_mov_b32_e32 v2, 0xdeadbeef                               // 000000009448: 7E0402FF DEADBEEF
	s_waitcnt vmcnt(0)                                         // 000000009450: BF8C0F70
	ds_pk_add_rtn_bf16 v2, v1, v3                              // 000000009454: D9700000 02000301
	s_waitcnt lgkmcnt(0)                                       // 00000000945C: BF8CC07F
	s_barrier                                                  // 000000009460: BF8A0000
	ds_read_b32 v3, v1                                         // 000000009464: D86C0000 03000001
	s_waitcnt lgkmcnt(0)                                       // 00000000946C: BF8CC07F
	global_store_dwordx2 v0, v[2:3], s[4:5]                    // 000000009470: DC748000 00040200
	s_endpgm                                                   // 000000009478: BF810000
	s_nop 0                                                    // 00000000947C: BF800000
	s_nop 0                                                    // 000000009480: BF800000
	s_nop 0                                                    // 000000009484: BF800000
	s_nop 0                                                    // 000000009488: BF800000
	s_nop 0                                                    // 00000000948C: BF800000
	s_nop 0                                                    // 000000009490: BF800000
	s_nop 0                                                    // 000000009494: BF800000
	s_nop 0                                                    // 000000009498: BF800000
	s_nop 0                                                    // 00000000949C: BF800000
	s_nop 0                                                    // 0000000094A0: BF800000
	s_nop 0                                                    // 0000000094A4: BF800000
	s_nop 0                                                    // 0000000094A8: BF800000
	s_nop 0                                                    // 0000000094AC: BF800000
	s_nop 0                                                    // 0000000094B0: BF800000
	s_nop 0                                                    // 0000000094B4: BF800000
	s_nop 0                                                    // 0000000094B8: BF800000
	s_nop 0                                                    // 0000000094BC: BF800000
	s_nop 0                                                    // 0000000094C0: BF800000
	s_nop 0                                                    // 0000000094C4: BF800000
	s_nop 0                                                    // 0000000094C8: BF800000
	s_nop 0                                                    // 0000000094CC: BF800000
	s_nop 0                                                    // 0000000094D0: BF800000
	s_nop 0                                                    // 0000000094D4: BF800000
	s_nop 0                                                    // 0000000094D8: BF800000
	s_nop 0                                                    // 0000000094DC: BF800000
	s_nop 0                                                    // 0000000094E0: BF800000
	s_nop 0                                                    // 0000000094E4: BF800000
	s_nop 0                                                    // 0000000094E8: BF800000
	s_nop 0                                                    // 0000000094EC: BF800000
	s_nop 0                                                    // 0000000094F0: BF800000
	s_nop 0                                                    // 0000000094F4: BF800000
	s_nop 0                                                    // 0000000094F8: BF800000
	s_nop 0                                                    // 0000000094FC: BF800000

0000000000009500 <ds_rsub_rtn_u64>:
	s_load_dwordx4 s[4:7], s[0:1], 0x0                         // 000000009500: C00A0100 00000000
	s_load_dwordx2 s[2:3], s[0:1], 0x10                        // 000000009508: C0060080 00000010
	v_lshlrev_b32_e32 v1, 3, v0                                // 000000009510: 24020083
	v_lshlrev_b32_e32 v0, 4, v0                                // 000000009514: 24000084
	s_waitcnt lgkmcnt(0)                                       // 000000009518: BF8CC07F
	global_load_dwordx2 v[2:3], v1, s[6:7]                     // 00000000951C: DC548000 02060001
	s_waitcnt vmcnt(0)                                         // 000000009524: BF8C0F70
	ds_write_b64 v1, v[2:3]                                    // 000000009528: D89A0000 00000201
	s_waitcnt lgkmcnt(0)                                       // 000000009530: BF8CC07F
	s_barrier                                                  // 000000009534: BF8A0000
	global_load_dwordx2 v[4:5], v1, s[2:3]                     // 000000009538: DC548000 04020001
	global_load_dwordx2 v[6:7], v1, s[2:3] offset:2048         // 000000009540: DC548800 06020001
	v_mov_b32_e32 v2, 0xdeadbeef                               // 000000009548: 7E0402FF DEADBEEF
	v_mov_b32_e32 v3, v2                                       // 000000009550: 7E060302
	s_waitcnt vmcnt(0)                                         // 000000009554: BF8C0F70
	ds_rsub_rtn_u64 v[2:3], v1, v[4:5]                         // 000000009558: D8C40000 02000401
	s_waitcnt lgkmcnt(0)                                       // 000000009560: BF8CC07F
	s_barrier                                                  // 000000009564: BF8A0000
	ds_read_b64 v[4:5], v1                                     // 000000009568: D8EC0000 04000001
	s_waitcnt lgkmcnt(0)                                       // 000000009570: BF8CC07F
	global_store_dwordx4 v0, v[2:5], s[4:5]                    // 000000009574: DC7C8000 00040200
	s_endpgm                                                   // 00000000957C: BF810000
	s_nop 0                                                    // 000000009580: BF800000
	s_nop 0                                                    // 000000009584: BF800000
	s_nop 0                                                    // 000000009588: BF800000
	s_nop 0                                                    // 00000000958C: BF800000
	s_nop 0                                                    // 000000009590: BF800000
	s_nop 0                                                    // 000000009594: BF800000
	s_nop 0                                                    // 000000009598: BF800000
	s_nop 0                                                    // 00000000959C: BF800000
	s_nop 0                                                    // 0000000095A0: BF800000
	s_nop 0                                                    // 0000000095A4: BF800000
	s_nop 0                                                    // 0000000095A8: BF800000
	s_nop 0                                                    // 0000000095AC: BF800000
	s_nop 0                                                    // 0000000095B0: BF800000
	s_nop 0                                                    // 0000000095B4: BF800000
	s_nop 0                                                    // 0000000095B8: BF800000
	s_nop 0                                                    // 0000000095BC: BF800000
	s_nop 0                                                    // 0000000095C0: BF800000
	s_nop 0                                                    // 0000000095C4: BF800000
	s_nop 0                                                    // 0000000095C8: BF800000
	s_nop 0                                                    // 0000000095CC: BF800000
	s_nop 0                                                    // 0000000095D0: BF800000
	s_nop 0                                                    // 0000000095D4: BF800000
	s_nop 0                                                    // 0000000095D8: BF800000
	s_nop 0                                                    // 0000000095DC: BF800000
	s_nop 0                                                    // 0000000095E0: BF800000
	s_nop 0                                                    // 0000000095E4: BF800000
	s_nop 0                                                    // 0000000095E8: BF800000
	s_nop 0                                                    // 0000000095EC: BF800000
	s_nop 0                                                    // 0000000095F0: BF800000
	s_nop 0                                                    // 0000000095F4: BF800000
	s_nop 0                                                    // 0000000095F8: BF800000
	s_nop 0                                                    // 0000000095FC: BF800000

0000000000009600 <ds_inc_rtn_u64>:
	s_load_dwordx4 s[4:7], s[0:1], 0x0                         // 000000009600: C00A0100 00000000
	s_load_dwordx2 s[2:3], s[0:1], 0x10                        // 000000009608: C0060080 00000010
	v_lshlrev_b32_e32 v1, 3, v0                                // 000000009610: 24020083
	v_lshlrev_b32_e32 v0, 4, v0                                // 000000009614: 24000084
	s_waitcnt lgkmcnt(0)                                       // 000000009618: BF8CC07F
	global_load_dwordx2 v[2:3], v1, s[6:7]                     // 00000000961C: DC548000 02060001
	s_waitcnt vmcnt(0)                                         // 000000009624: BF8C0F70
	ds_write_b64 v1, v[2:3]                                    // 000000009628: D89A0000 00000201
	s_waitcnt lgkmcnt(0)                                       // 000000009630: BF8CC07F
	s_barrier                                                  // 000000009634: BF8A0000
	global_load_dwordx2 v[4:5], v1, s[2:3]                     // 000000009638: DC548000 04020001
	global_load_dwordx2 v[6:7], v1, s[2:3] offset:2048         // 000000009640: DC548800 06020001
	v_mov_b32_e32 v2, 0xdeadbeef                               // 000000009648: 7E0402FF DEADBEEF
	v_mov_b32_e32 v3, v2                                       // 000000009650: 7E060302
	s_waitcnt vmcnt(0)                                         // 000000009654: BF8C0F70
	ds_inc_rtn_u64 v[2:3], v1, v[4:5]                          // 000000009658: D8C60000 02000401
	s_waitcnt lgkmcnt(0)                                       // 000000009660: BF8CC07F
	s_barrier                                                  // 000000009664: BF8A0000
	ds_read_b64 v[4:5], v1                                     // 000000009668: D8EC0000 04000001
	s_waitcnt lgkmcnt(0)                                       // 000000009670: BF8CC07F
	global_store_dwordx4 v0, v[2:5], s[4:5]                    // 000000009674: DC7C8000 00040200
	s_endpgm                                                   // 00000000967C: BF810000
	s_nop 0                                                    // 000000009680: BF800000
	s_nop 0                                                    // 000000009684: BF800000
	s_nop 0                                                    // 000000009688: BF800000
	s_nop 0                                                    // 00000000968C: BF800000
	s_nop 0                                                    // 000000009690: BF800000
	s_nop 0                                                    // 000000009694: BF800000
	s_nop 0                                                    // 000000009698: BF800000
	s_nop 0                                                    // 00000000969C: BF800000
	s_nop 0                                                    // 0000000096A0: BF800000
	s_nop 0                                                    // 0000000096A4: BF800000
	s_nop 0                                                    // 0000000096A8: BF800000
	s_nop 0                                                    // 0000000096AC: BF800000
	s_nop 0                                                    // 0000000096B0: BF800000
	s_nop 0                                                    // 0000000096B4: BF800000
	s_nop 0                                                    // 0000000096B8: BF800000
	s_nop 0                                                    // 0000000096BC: BF800000
	s_nop 0                                                    // 0000000096C0: BF800000
	s_nop 0                                                    // 0000000096C4: BF800000
	s_nop 0                                                    // 0000000096C8: BF800000
	s_nop 0                                                    // 0000000096CC: BF800000
	s_nop 0                                                    // 0000000096D0: BF800000
	s_nop 0                                                    // 0000000096D4: BF800000
	s_nop 0                                                    // 0000000096D8: BF800000
	s_nop 0                                                    // 0000000096DC: BF800000
	s_nop 0                                                    // 0000000096E0: BF800000
	s_nop 0                                                    // 0000000096E4: BF800000
	s_nop 0                                                    // 0000000096E8: BF800000
	s_nop 0                                                    // 0000000096EC: BF800000
	s_nop 0                                                    // 0000000096F0: BF800000
	s_nop 0                                                    // 0000000096F4: BF800000
	s_nop 0                                                    // 0000000096F8: BF800000
	s_nop 0                                                    // 0000000096FC: BF800000

0000000000009700 <ds_dec_rtn_u64>:
	s_load_dwordx4 s[4:7], s[0:1], 0x0                         // 000000009700: C00A0100 00000000
	s_load_dwordx2 s[2:3], s[0:1], 0x10                        // 000000009708: C0060080 00000010
	v_lshlrev_b32_e32 v1, 3, v0                                // 000000009710: 24020083
	v_lshlrev_b32_e32 v0, 4, v0                                // 000000009714: 24000084
	s_waitcnt lgkmcnt(0)                                       // 000000009718: BF8CC07F
	global_load_dwordx2 v[2:3], v1, s[6:7]                     // 00000000971C: DC548000 02060001
	s_waitcnt vmcnt(0)                                         // 000000009724: BF8C0F70
	ds_write_b64 v1, v[2:3]                                    // 000000009728: D89A0000 00000201
	s_waitcnt lgkmcnt(0)                                       // 000000009730: BF8CC07F
	s_barrier                                                  // 000000009734: BF8A0000
	global_load_dwordx2 v[4:5], v1, s[2:3]                     // 000000009738: DC548000 04020001
	global_load_dwordx2 v[6:7], v1, s[2:3] offset:2048         // 000000009740: DC548800 06020001
	v_mov_b32_e32 v2, 0xdeadbeef                               // 000000009748: 7E0402FF DEADBEEF
	v_mov_b32_e32 v3, v2                                       // 000000009750: 7E060302
	s_waitcnt vmcnt(0)                                         // 000000009754: BF8C0F70
	ds_dec_rtn_u64 v[2:3], v1, v[4:5]                          // 000000009758: D8C80000 02000401
	s_waitcnt lgkmcnt(0)                                       // 000000009760: BF8CC07F
	s_barrier                                                  // 000000009764: BF8A0000
	ds_read_b64 v[4:5], v1                                     // 000000009768: D8EC0000 04000001
	s_waitcnt lgkmcnt(0)                                       // 000000009770: BF8CC07F
	global_store_dwordx4 v0, v[2:5], s[4:5]                    // 000000009774: DC7C8000 00040200
	s_endpgm                                                   // 00000000977C: BF810000
	s_nop 0                                                    // 000000009780: BF800000
	s_nop 0                                                    // 000000009784: BF800000
	s_nop 0                                                    // 000000009788: BF800000
	s_nop 0                                                    // 00000000978C: BF800000
	s_nop 0                                                    // 000000009790: BF800000
	s_nop 0                                                    // 000000009794: BF800000
	s_nop 0                                                    // 000000009798: BF800000
	s_nop 0                                                    // 00000000979C: BF800000
	s_nop 0                                                    // 0000000097A0: BF800000
	s_nop 0                                                    // 0000000097A4: BF800000
	s_nop 0                                                    // 0000000097A8: BF800000
	s_nop 0                                                    // 0000000097AC: BF800000
	s_nop 0                                                    // 0000000097B0: BF800000
	s_nop 0                                                    // 0000000097B4: BF800000
	s_nop 0                                                    // 0000000097B8: BF800000
	s_nop 0                                                    // 0000000097BC: BF800000
	s_nop 0                                                    // 0000000097C0: BF800000
	s_nop 0                                                    // 0000000097C4: BF800000
	s_nop 0                                                    // 0000000097C8: BF800000
	s_nop 0                                                    // 0000000097CC: BF800000
	s_nop 0                                                    // 0000000097D0: BF800000
	s_nop 0                                                    // 0000000097D4: BF800000
	s_nop 0                                                    // 0000000097D8: BF800000
	s_nop 0                                                    // 0000000097DC: BF800000
	s_nop 0                                                    // 0000000097E0: BF800000
	s_nop 0                                                    // 0000000097E4: BF800000
	s_nop 0                                                    // 0000000097E8: BF800000
	s_nop 0                                                    // 0000000097EC: BF800000
	s_nop 0                                                    // 0000000097F0: BF800000
	s_nop 0                                                    // 0000000097F4: BF800000
	s_nop 0                                                    // 0000000097F8: BF800000
	s_nop 0                                                    // 0000000097FC: BF800000

0000000000009800 <ds_dec_u64>:
	s_load_dwordx4 s[4:7], s[0:1], 0x0                         // 000000009800: C00A0100 00000000
	s_load_dwordx2 s[2:3], s[0:1], 0x10                        // 000000009808: C0060080 00000010
	v_lshlrev_b32_e32 v1, 3, v0                                // 000000009810: 24020083
	v_lshlrev_b32_e32 v0, 4, v0                                // 000000009814: 24000084
	s_waitcnt lgkmcnt(0)                                       // 000000009818: BF8CC07F
	global_load_dwordx2 v[2:3], v1, s[6:7]                     // 00000000981C: DC548000 02060001
	s_waitcnt vmcnt(0)                                         // 000000009824: BF8C0F70
	ds_write_b64 v1, v[2:3]                                    // 000000009828: D89A0000 00000201
	s_waitcnt lgkmcnt(0)                                       // 000000009830: BF8CC07F
	s_barrier                                                  // 000000009834: BF8A0000
	global_load_dwordx2 v[4:5], v1, s[2:3]                     // 000000009838: DC548000 04020001
	global_load_dwordx2 v[6:7], v1, s[2:3] offset:2048         // 000000009840: DC548800 06020001
	v_mov_b32_e32 v2, 0xdeadbeef                               // 000000009848: 7E0402FF DEADBEEF
	v_mov_b32_e32 v3, v2                                       // 000000009850: 7E060302
	s_waitcnt vmcnt(0)                                         // 000000009854: BF8C0F70
	ds_dec_u64 v1, v[4:5]                                      // 000000009858: D8880000 00000401
	s_waitcnt lgkmcnt(0)                                       // 000000009860: BF8CC07F
	s_barrier                                                  // 000000009864: BF8A0000
	ds_read_b64 v[4:5], v1                                     // 000000009868: D8EC0000 04000001
	s_waitcnt lgkmcnt(0)                                       // 000000009870: BF8CC07F
	global_store_dwordx4 v0, v[2:5], s[4:5]                    // 000000009874: DC7C8000 00040200
	s_endpgm                                                   // 00000000987C: BF810000
	s_nop 0                                                    // 000000009880: BF800000
	s_nop 0                                                    // 000000009884: BF800000
	s_nop 0                                                    // 000000009888: BF800000
	s_nop 0                                                    // 00000000988C: BF800000
	s_nop 0                                                    // 000000009890: BF800000
	s_nop 0                                                    // 000000009894: BF800000
	s_nop 0                                                    // 000000009898: BF800000
	s_nop 0                                                    // 00000000989C: BF800000
	s_nop 0                                                    // 0000000098A0: BF800000
	s_nop 0                                                    // 0000000098A4: BF800000
	s_nop 0                                                    // 0000000098A8: BF800000
	s_nop 0                                                    // 0000000098AC: BF800000
	s_nop 0                                                    // 0000000098B0: BF800000
	s_nop 0                                                    // 0000000098B4: BF800000
	s_nop 0                                                    // 0000000098B8: BF800000
	s_nop 0                                                    // 0000000098BC: BF800000
	s_nop 0                                                    // 0000000098C0: BF800000
	s_nop 0                                                    // 0000000098C4: BF800000
	s_nop 0                                                    // 0000000098C8: BF800000
	s_nop 0                                                    // 0000000098CC: BF800000
	s_nop 0                                                    // 0000000098D0: BF800000
	s_nop 0                                                    // 0000000098D4: BF800000
	s_nop 0                                                    // 0000000098D8: BF800000
	s_nop 0                                                    // 0000000098DC: BF800000
	s_nop 0                                                    // 0000000098E0: BF800000
	s_nop 0                                                    // 0000000098E4: BF800000
	s_nop 0                                                    // 0000000098E8: BF800000
	s_nop 0                                                    // 0000000098EC: BF800000
	s_nop 0                                                    // 0000000098F0: BF800000
	s_nop 0                                                    // 0000000098F4: BF800000
	s_nop 0                                                    // 0000000098F8: BF800000
	s_nop 0                                                    // 0000000098FC: BF800000

0000000000009900 <ds_mskor_rtn_b64>:
	s_load_dwordx4 s[4:7], s[0:1], 0x0                         // 000000009900: C00A0100 00000000
	s_load_dwordx2 s[2:3], s[0:1], 0x10                        // 000000009908: C0060080 00000010
	v_lshlrev_b32_e32 v1, 3, v0                                // 000000009910: 24020083
	v_lshlrev_b32_e32 v0, 4, v0                                // 000000009914: 24000084
	s_waitcnt lgkmcnt(0)                                       // 000000009918: BF8CC07F
	global_load_dwordx2 v[2:3], v1, s[6:7]                     // 00000000991C: DC548000 02060001
	s_waitcnt vmcnt(0)                                         // 000000009924: BF8C0F70
	ds_write_b64 v1, v[2:3]                                    // 000000009928: D89A0000 00000201
	s_waitcnt lgkmcnt(0)                                       // 000000009930: BF8CC07F
	s_barrier                                                  // 000000009934: BF8A0000
	global_load_dwordx2 v[4:5], v1, s[2:3]                     // 000000009938: DC548000 04020001
	global_load_dwordx2 v[6:7], v1, s[2:3] offset:2048         // 000000009940: DC548800 06020001
	v_mov_b32_e32 v2, 0xdeadbeef                               // 000000009948: 7E0402FF DEADBEEF
	v_mov_b32_e32 v3, v2                                       // 000000009950: 7E060302
	s_waitcnt vmcnt(0)                                         // 000000009954: BF8C0F70
	ds_mskor_rtn_b64 v[2:3], v1, v[4:5], v[6:7]                // 000000009958: D8D80000 02060401
	s_waitcnt lgkmcnt(0)                                       // 000000009960: BF8CC07F
	s_barrier                                                  // 000000009964: BF8A0000
	ds_read_b64 v[4:5], v1                                     // 000000009968: D8EC0000 04000001
	s_waitcnt lgkmcnt(0)                                       // 000000009970: BF8CC07F
	global_store_dwordx4 v0, v[2:5], s[4:5]                    // 000000009974: DC7C8000 00040200
	s_endpgm                                                   // 00000000997C: BF810000
	s_nop 0                                                    // 000000009980: BF800000
	s_nop 0                                                    // 000000009984: BF800000
	s_nop 0                                                    // 000000009988: BF800000
	s_nop 0                                                    // 00000000998C: BF800000
	s_nop 0                                                    // 000000009990: BF800000
	s_nop 0                                                    // 000000009994: BF800000
	s_nop 0                                                    // 000000009998: BF800000
	s_nop 0                                                    // 00000000999C: BF800000
	s_nop 0                                                    // 0000000099A0: BF800000
	s_nop 0                                                    // 0000000099A4: BF800000
	s_nop 0                                                    // 0000000099A8: BF800000
	s_nop 0                                                    // 0000000099AC: BF800000
	s_nop 0                                                    // 0000000099B0: BF800000
	s_nop 0                                                    // 0000000099B4: BF800000
	s_nop 0                                                    // 0000000099B8: BF800000
	s_nop 0                                                    // 0000000099BC: BF800000
	s_nop 0                                                    // 0000000099C0: BF800000
	s_nop 0                                                    // 0000000099C4: BF800000
	s_nop 0                                                    // 0000000099C8: BF800000
	s_nop 0                                                    // 0000000099CC: BF800000
	s_nop 0                                                    // 0000000099D0: BF800000
	s_nop 0                                                    // 0000000099D4: BF800000
	s_nop 0                                                    // 0000000099D8: BF800000
	s_nop 0                                                    // 0000000099DC: BF800000
	s_nop 0                                                    // 0000000099E0: BF800000
	s_nop 0                                                    // 0000000099E4: BF800000
	s_nop 0                                                    // 0000000099E8: BF800000
	s_nop 0                                                    // 0000000099EC: BF800000
	s_nop 0                                                    // 0000000099F0: BF800000
	s_nop 0                                                    // 0000000099F4: BF800000
	s_nop 0                                                    // 0000000099F8: BF800000
	s_nop 0                                                    // 0000000099FC: BF800000

0000000000009a00 <ds_min_rtn_f64>:
	s_load_dwordx4 s[4:7], s[0:1], 0x0                         // 000000009A00: C00A0100 00000000
	s_load_dwordx2 s[2:3], s[0:1], 0x10                        // 000000009A08: C0060080 00000010
	v_lshlrev_b32_e32 v1, 3, v0                                // 000000009A10: 24020083
	v_lshlrev_b32_e32 v0, 4, v0                                // 000000009A14: 24000084
	s_waitcnt lgkmcnt(0)                                       // 000000009A18: BF8CC07F
	global_load_dwordx2 v[2:3], v1, s[6:7]                     // 000000009A1C: DC548000 02060001
	s_waitcnt vmcnt(0)                                         // 000000009A24: BF8C0F70
	ds_write_b64 v1, v[2:3]                                    // 000000009A28: D89A0000 00000201
	s_waitcnt lgkmcnt(0)                                       // 000000009A30: BF8CC07F
	s_barrier                                                  // 000000009A34: BF8A0000
	global_load_dwordx2 v[4:5], v1, s[2:3]                     // 000000009A38: DC548000 04020001
	global_load_dwordx2 v[6:7], v1, s[2:3] offset:2048         // 000000009A40: DC548800 06020001
	v_mov_b32_e32 v2, 0xdeadbeef                               // 000000009A48: 7E0402FF DEADBEEF
	v_mov_b32_e32 v3, v2                                       // 000000009A50: 7E060302
	s_waitcnt vmcnt(0)                                         // 000000009A54: BF8C0F70
	ds_min_rtn_f64 v[2:3], v1, v[4:5]                          // 000000009A58: D8E40000 02000401
	s_waitcnt lgkmcnt(0)                                       // 000000009A60: BF8CC07F
	s_barrier                                                  // 000000009A64: BF8A0000
	ds_read_b64 v[4:5], v1                                     // 000000009A68: D8EC0000 04000001
	s_waitcnt lgkmcnt(0)                                       // 000000009A70: BF8CC07F
	global_store_dwordx4 v0, v[2:5], s[4:5]                    // 000000009A74: DC7C8000 00040200
	s_endpgm                                                   // 000000009A7C: BF810000
	s_nop 0                                                    // 000000009A80: BF800000
	s_nop 0                                                    // 000000009A84: BF800000
	s_nop 0                                                    // 000000009A88: BF800000
	s_nop 0                                                    // 000000009A8C: BF800000
	s_nop 0                                                    // 000000009A90: BF800000
	s_nop 0                                                    // 000000009A94: BF800000
	s_nop 0                                                    // 000000009A98: BF800000
	s_nop 0                                                    // 000000009A9C: BF800000
	s_nop 0                                                    // 000000009AA0: BF800000
	s_nop 0                                                    // 000000009AA4: BF800000
	s_nop 0                                                    // 000000009AA8: BF800000
	s_nop 0                                                    // 000000009AAC: BF800000
	s_nop 0                                                    // 000000009AB0: BF800000
	s_nop 0                                                    // 000000009AB4: BF800000
	s_nop 0                                                    // 000000009AB8: BF800000
	s_nop 0                                                    // 000000009ABC: BF800000
	s_nop 0                                                    // 000000009AC0: BF800000
	s_nop 0                                                    // 000000009AC4: BF800000
	s_nop 0                                                    // 000000009AC8: BF800000
	s_nop 0                                                    // 000000009ACC: BF800000
	s_nop 0                                                    // 000000009AD0: BF800000
	s_nop 0                                                    // 000000009AD4: BF800000
	s_nop 0                                                    // 000000009AD8: BF800000
	s_nop 0                                                    // 000000009ADC: BF800000
	s_nop 0                                                    // 000000009AE0: BF800000
	s_nop 0                                                    // 000000009AE4: BF800000
	s_nop 0                                                    // 000000009AE8: BF800000
	s_nop 0                                                    // 000000009AEC: BF800000
	s_nop 0                                                    // 000000009AF0: BF800000
	s_nop 0                                                    // 000000009AF4: BF800000
	s_nop 0                                                    // 000000009AF8: BF800000
	s_nop 0                                                    // 000000009AFC: BF800000

0000000000009b00 <ds_max_f64>:
	s_load_dwordx4 s[4:7], s[0:1], 0x0                         // 000000009B00: C00A0100 00000000
	s_load_dwordx2 s[2:3], s[0:1], 0x10                        // 000000009B08: C0060080 00000010
	v_lshlrev_b32_e32 v1, 3, v0                                // 000000009B10: 24020083
	v_lshlrev_b32_e32 v0, 4, v0                                // 000000009B14: 24000084
	s_waitcnt lgkmcnt(0)                                       // 000000009B18: BF8CC07F
	global_load_dwordx2 v[2:3], v1, s[6:7]                     // 000000009B1C: DC548000 02060001
	s_waitcnt vmcnt(0)                                         // 000000009B24: BF8C0F70
	ds_write_b64 v1, v[2:3]                                    // 000000009B28: D89A0000 00000201
	s_waitcnt lgkmcnt(0)                                       // 000000009B30: BF8CC07F
	s_barrier                                                  // 000000009B34: BF8A0000
	global_load_dwordx2 v[4:5], v1, s[2:3]                     // 000000009B38: DC548000 04020001
	global_load_dwordx2 v[6:7], v1, s[2:3] offset:2048         // 000000009B40: DC548800 06020001
	v_mov_b32_e32 v2, 0xdeadbeef                               // 000000009B48: 7E0402FF DEADBEEF
	v_mov_b32_e32 v3, v2                                       // 000000009B50: 7E060302
	s_waitcnt vmcnt(0)                                         // 000000009B54: BF8C0F70
	ds_max_f64 v1, v[4:5]                                      // 000000009B58: D8A60000 00000401
	s_waitcnt lgkmcnt(0)                                       // 000000009B60: BF8CC07F
	s_barrier                                                  // 000000009B64: BF8A0000
	ds_read_b64 v[4:5], v1                                     // 000000009B68: D8EC0000 04000001
	s_waitcnt lgkmcnt(0)                                       // 000000009B70: BF8CC07F
	global_store_dwordx4 v0, v[2:5], s[4:5]                    // 000000009B74: DC7C8000 00040200
	s_endpgm                                                   // 000000009B7C: BF810000
	s_nop 0                                                    // 000000009B80: BF800000
	s_nop 0                                                    // 000000009B84: BF800000
	s_nop 0                                                    // 000000009B88: BF800000
	s_nop 0                                                    // 000000009B8C: BF800000
	s_nop 0                                                    // 000000009B90: BF800000
	s_nop 0                                                    // 000000009B94: BF800000
	s_nop 0                                                    // 000000009B98: BF800000
	s_nop 0                                                    // 000000009B9C: BF800000
	s_nop 0                                                    // 000000009BA0: BF800000
	s_nop 0                                                    // 000000009BA4: BF800000
	s_nop 0                                                    // 000000009BA8: BF800000
	s_nop 0                                                    // 000000009BAC: BF800000
	s_nop 0                                                    // 000000009BB0: BF800000
	s_nop 0                                                    // 000000009BB4: BF800000
	s_nop 0                                                    // 000000009BB8: BF800000
	s_nop 0                                                    // 000000009BBC: BF800000
	s_nop 0                                                    // 000000009BC0: BF800000
	s_nop 0                                                    // 000000009BC4: BF800000
	s_nop 0                                                    // 000000009BC8: BF800000
	s_nop 0                                                    // 000000009BCC: BF800000
	s_nop 0                                                    // 000000009BD0: BF800000
	s_nop 0                                                    // 000000009BD4: BF800000
	s_nop 0                                                    // 000000009BD8: BF800000
	s_nop 0                                                    // 000000009BDC: BF800000
	s_nop 0                                                    // 000000009BE0: BF800000
	s_nop 0                                                    // 000000009BE4: BF800000
	s_nop 0                                                    // 000000009BE8: BF800000
	s_nop 0                                                    // 000000009BEC: BF800000
	s_nop 0                                                    // 000000009BF0: BF800000
	s_nop 0                                                    // 000000009BF4: BF800000
	s_nop 0                                                    // 000000009BF8: BF800000
	s_nop 0                                                    // 000000009BFC: BF800000

0000000000009c00 <ds_condxchg32_rtn_b64>:
	s_load_dwordx4 s[4:7], s[0:1], 0x0                         // 000000009C00: C00A0100 00000000
	s_load_dwordx2 s[2:3], s[0:1], 0x10                        // 000000009C08: C0060080 00000010
	v_lshlrev_b32_e32 v1, 3, v0                                // 000000009C10: 24020083
	v_lshlrev_b32_e32 v0, 4, v0                                // 000000009C14: 24000084
	s_waitcnt lgkmcnt(0)                                       // 000000009C18: BF8CC07F
	global_load_dwordx2 v[2:3], v1, s[6:7]                     // 000000009C1C: DC548000 02060001
	s_waitcnt vmcnt(0)                                         // 000000009C24: BF8C0F70
	ds_write_b64 v1, v[2:3]                                    // 000000009C28: D89A0000 00000201
	s_waitcnt lgkmcnt(0)                                       // 000000009C30: BF8CC07F
	s_barrier                                                  // 000000009C34: BF8A0000
	global_load_dwordx2 v[4:5], v1, s[2:3]                     // 000000009C38: DC548000 04020001
	global_load_dwordx2 v[6:7], v1, s[2:3] offset:2048         // 000000009C40: DC548800 06020001
	v_mov_b32_e32 v2, 0xdeadbeef                               // 000000009C48: 7E0402FF DEADBEEF
	v_mov_b32_e32 v3, v2                                       // 000000009C50: 7E060302
	s_waitcnt vmcnt(0)                                         // 000000009C54: BF8C0F70
	ds_condxchg32_rtn_b64 v[2:3], v1, v[4:5]                   // 000000009C58: D8FC0000 02000401
	s_waitcnt lgkmcnt(0)                                       // 000000009C60: BF8CC07F
	s_barrier                                                  // 000000009C64: BF8A0000
	ds_read_b64 v[4:5], v1                                     // 000000009C68: D8EC0000 04000001
	s_waitcnt lgkmcnt(0)                                       // 000000009C70: BF8CC07F
	global_store_dwordx4 v0, v[2:5], s[4:5]                    // 000000009C74: DC7C8000 00040200
	s_endpgm                                                   // 000000009C7C: BF810000
	s_nop 0                                                    // 000000009C80: BF800000
	s_nop 0                                                    // 000000009C84: BF800000
	s_nop 0                                                    // 000000009C88: BF800000
	s_nop 0                                                    // 000000009C8C: BF800000
	s_nop 0                                                    // 000000009C90: BF800000
	s_nop 0                                                    // 000000009C94: BF800000
	s_nop 0                                                    // 000000009C98: BF800000
	s_nop 0                                                    // 000000009C9C: BF800000
	s_nop 0                                                    // 000000009CA0: BF800000
	s_nop 0                                                    // 000000009CA4: BF800000
	s_nop 0                                                    // 000000009CA8: BF800000
	s_nop 0                                                    // 000000009CAC: BF800000
	s_nop 0                                                    // 000000009CB0: BF800000
	s_nop 0                                                    // 000000009CB4: BF800000
	s_nop 0                                                    // 000000009CB8: BF800000
	s_nop 0                                                    // 000000009CBC: BF800000
	s_nop 0                                                    // 000000009CC0: BF800000
	s_nop 0                                                    // 000000009CC4: BF800000
	s_nop 0                                                    // 000000009CC8: BF800000
	s_nop 0                                                    // 000000009CCC: BF800000
	s_nop 0                                                    // 000000009CD0: BF800000
	s_nop 0                                                    // 000000009CD4: BF800000
	s_nop 0                                                    // 000000009CD8: BF800000
	s_nop 0                                                    // 000000009CDC: BF800000
	s_nop 0                                                    // 000000009CE0: BF800000
	s_nop 0                                                    // 000000009CE4: BF800000
	s_nop 0                                                    // 000000009CE8: BF800000
	s_nop 0                                                    // 000000009CEC: BF800000
	s_nop 0                                                    // 000000009CF0: BF800000
	s_nop 0                                                    // 000000009CF4: BF800000
	s_nop 0                                                    // 000000009CF8: BF800000
	s_nop 0                                                    // 000000009CFC: BF800000

0000000000009d00 <ds_cmpst_rtn_f32>:
	s_load_dwordx4 s[4:7], s[0:1], 0x0                         // 000000009D00: C00A0100 00000000
	s_load_dwordx2 s[2:3], s[0:1], 0x10                        // 000000009D08: C0060080 00000010
	v_lshlrev_b32_e32 v1, 2, v0                                // 000000009D10: 24020082
	v_lshlrev_b32_e32 v0, 3, v0                                // 000000009D14: 24000083
	s_waitcnt lgkmcnt(0)                                       // 000000009D18: BF8CC07F
	global_load_dword v2, v1, s[6:7]                           // 000000009D1C: DC508000 02060001
	s_waitcnt vmcnt(0)                                         // 000000009D24: BF8C0F70
	ds_write_b32 v1, v2                                        // 000000009D28: D81A0000 00000201
	s_waitcnt lgkmcnt(0)                                       // 000000009D30: BF8CC07F
	s_barrier                                                  // 000000009D34: BF8A0000
	global_load_dword v3, v1, s[2:3]                           // 000000009D38: DC508000 03020001
	global_load_dword v4, v1, s[2:3] offset:1024               // 000000009D40: DC508400 04020001
	v_mov_b32_e32 v2, 0xdeadbeef                               // 000000009D48: 7E0402FF DEADBEEF
	s_waitcnt vmcnt(0)                                         // 000000009D50: BF8C0F70
	ds_cmpst_rtn_f32 v2, v1, v3, v4                            // 000000009D54: D8620000 02040301
	s_waitcnt lgkmcnt(0)                                       // 000000009D5C: BF8CC07F
	s_barrier                                                  // 000000009D60: BF8A0000
	ds_read_b32 v3, v1                                         // 000000009D64: D86C0000 03000001
	s_waitcnt lgkmcnt(0)                                       // 000000009D6C: BF8CC07F
	global_store_dwordx2 v0, v[2:3], s[4:5]                    // 000000009D70: DC748000 00040200
	s_endpgm                                                   // 000000009D78: BF810000
	s_nop 0                                                    // 000000009D7C: BF800000
	s_nop 0                                                    // 000000009D80: BF800000
	s_nop 0                                                    // 000000009D84: BF800000
	s_nop 0                                                    // 000000009D88: BF800000
	s_nop 0                                                    // 000000009D8C: BF800000
	s_nop 0                                                    // 000000009D90: BF800000
	s_nop 0                                                    // 000000009D94: BF800000
	s_nop 0                                                    // 000000009D98: BF800000
	s_nop 0                                                    // 000000009D9C: BF800000
	s_nop 0                                                    // 000000009DA0: BF800000
	s_nop 0                                                    // 000000009DA4: BF800000
	s_nop 0                                                    // 000000009DA8: BF800000
	s_nop 0                                                    // 000000009DAC: BF800000
	s_nop 0                                                    // 000000009DB0: BF800000
	s_nop 0                                                    // 000000009DB4: BF800000
	s_nop 0                                                    // 000000009DB8: BF800000
	s_nop 0                                                    // 000000009DBC: BF800000
	s_nop 0                                                    // 000000009DC0: BF800000
	s_nop 0                                                    // 000000009DC4: BF800000
	s_nop 0                                                    // 000000009DC8: BF800000
	s_nop 0                                                    // 000000009DCC: BF800000
	s_nop 0                                                    // 000000009DD0: BF800000
	s_nop 0                                                    // 000000009DD4: BF800000
	s_nop 0                                                    // 000000009DD8: BF800000
	s_nop 0                                                    // 000000009DDC: BF800000
	s_nop 0                                                    // 000000009DE0: BF800000
	s_nop 0                                                    // 000000009DE4: BF800000
	s_nop 0                                                    // 000000009DE8: BF800000
	s_nop 0                                                    // 000000009DEC: BF800000
	s_nop 0                                                    // 000000009DF0: BF800000
	s_nop 0                                                    // 000000009DF4: BF800000
	s_nop 0                                                    // 000000009DF8: BF800000
	s_nop 0                                                    // 000000009DFC: BF800000

0000000000009e00 <ds_wrap_rtn_b32>:
	s_load_dwordx4 s[4:7], s[0:1], 0x0                         // 000000009E00: C00A0100 00000000
	s_load_dwordx2 s[2:3], s[0:1], 0x10                        // 000000009E08: C0060080 00000010
	v_lshlrev_b32_e32 v1, 2, v0                                // 000000009E10: 24020082
	v_lshlrev_b32_e32 v0, 3, v0                                // 000000009E14: 24000083
	s_waitcnt lgkmcnt(0)                                       // 000000009E18: BF8CC07F
	global_load_dword v2, v1, s[6:7]                           // 000000009E1C: DC508000 02060001
	s_waitcnt vmcnt(0)                                         // 000000009E24: BF8C0F70
	ds_write_b32 v1, v2                                        // 000000009E28: D81A0000 00000201
	s_waitcnt lgkmcnt(0)                                       // 000000009E30: BF8CC07F
	s_barrier                                                  // 000000009E34: BF8A0000
	global_load_dword v3, v1, s[2:3]                           // 000000009E38: DC508000 03020001
	global_load_dword v4, v1, s[2:3] offset:1024               // 000000009E40: DC508400 04020001
	v_mov_b32_e32 v2, 0xdeadbeef                               // 000000009E48: 7E0402FF DEADBEEF
	s_waitcnt vmcnt(0)                                         // 000000009E50: BF8C0F70
	ds_wrap_rtn_b32 v2, v1, v3, v4                             // 000000009E54: D8680000 02040301
	s_waitcnt lgkmcnt(0)                                       // 000000009E5C: BF8CC07F
	s_barrier                                                  // 000000009E60: BF8A0000
	ds_read_b32 v3, v1                                         // 000000009E64: D86C0000 03000001
	s_waitcnt lgkmcnt(0)                                       // 000000009E6C: BF8CC07F
	global_store_dwordx2 v0, v[2:3], s[4:5]                    // 000000009E70: DC748000 00040200
	s_endpgm                                                   // 000000009E78: BF810000
	s_nop 0                                                    // 000000009E7C: BF800000
	s_nop 0                                                    // 000000009E80: BF800000
	s_nop 0                                                    // 000000009E84: BF800000
	s_nop 0                                                    // 000000009E88: BF800000
	s_nop 0                                                    // 000000009E8C: BF800000
	s_nop 0                                                    // 000000009E90: BF800000
	s_nop 0                                                    // 000000009E94: BF800000
	s_nop 0                                                    // 000000009E98: BF800000
	s_nop 0                                                    // 000000009E9C: BF800000
	s_nop 0                                                    // 000000009EA0: BF800000
	s_nop 0                                                    // 000000009EA4: BF800000
	s_nop 0                                                    // 000000009EA8: BF800000
	s_nop 0                                                    // 000000009EAC: BF800000
	s_nop 0                                                    // 000000009EB0: BF800000
	s_nop 0                                                    // 000000009EB4: BF800000
	s_nop 0                                                    // 000000009EB8: BF800000
	s_nop 0                                                    // 000000009EBC: BF800000
	s_nop 0                                                    // 000000009EC0: BF800000
	s_nop 0                                                    // 000000009EC4: BF800000
	s_nop 0                                                    // 000000009EC8: BF800000
	s_nop 0                                                    // 000000009ECC: BF800000
	s_nop 0                                                    // 000000009ED0: BF800000
	s_nop 0                                                    // 000000009ED4: BF800000
	s_nop 0                                                    // 000000009ED8: BF800000
	s_nop 0                                                    // 000000009EDC: BF800000
	s_nop 0                                                    // 000000009EE0: BF800000
	s_nop 0                                                    // 000000009EE4: BF800000
	s_nop 0                                                    // 000000009EE8: BF800000
	s_nop 0                                                    // 000000009EEC: BF800000
	s_nop 0                                                    // 000000009EF0: BF800000
	s_nop 0                                                    // 000000009EF4: BF800000
	s_nop 0                                                    // 000000009EF8: BF800000
	s_nop 0                                                    // 000000009EFC: BF800000

0000000000009f00 <ds_cmpst_rtn_f64>:
	s_load_dwordx4 s[4:7], s[0:1], 0x0                         // 000000009F00: C00A0100 00000000
	s_load_dwordx2 s[2:3], s[0:1], 0x10                        // 000000009F08: C0060080 00000010
	v_lshlrev_b32_e32 v1, 3, v0                                // 000000009F10: 24020083
	v_lshlrev_b32_e32 v0, 4, v0                                // 000000009F14: 24000084
	s_waitcnt lgkmcnt(0)                                       // 000000009F18: BF8CC07F
	global_load_dwordx2 v[2:3], v1, s[6:7]                     // 000000009F1C: DC548000 02060001
	s_waitcnt vmcnt(0)                                         // 000000009F24: BF8C0F70
	ds_write_b64 v1, v[2:3]                                    // 000000009F28: D89A0000 00000201
	s_waitcnt lgkmcnt(0)                                       // 000000009F30: BF8CC07F
	s_barrier                                                  // 000000009F34: BF8A0000
	global_load_dwordx2 v[4:5], v1, s[2:3]                     // 000000009F38: DC548000 04020001
	global_load_dwordx2 v[6:7], v1, s[2:3] offset:2048         // 000000009F40: DC548800 06020001
	v_mov_b32_e32 v2, 0xdeadbeef                               // 000000009F48: 7E0402FF DEADBEEF
	v_mov_b32_e32 v3, v2                                       // 000000009F50: 7E060302
	s_waitcnt vmcnt(0)                                         // 000000009F54: BF8C0F70
	ds_cmpst_rtn_f64 v[2:3], v1, v[4:5], v[6:7]                // 000000009F58: D8E20000 02060401
	s_waitcnt lgkmcnt(0)                                       // 000000009F60: BF8CC07F
	s_barrier                                                  // 000000009F64: BF8A0000
	ds_read_b64 v[4:5], v1                                     // 000000009F68: D8EC0000 04000001
	s_waitcnt lgkmcnt(0)                                       // 000000009F70: BF8CC07F
	global_store_dwordx4 v0, v[2:5], s[4:5]                    // 000000009F74: DC7C8000 00040200
	s_endpgm                                                   // 000000009F7C: BF810000
	s_nop 0                                                    // 000000009F80: BF800000
	s_nop 0                                                    // 000000009F84: BF800000
	s_nop 0                                                    // 000000009F88: BF800000
	s_nop 0                                                    // 000000009F8C: BF800000
	s_nop 0                                                    // 000000009F90: BF800000
	s_nop 0                                                    // 000000009F94: BF800000
	s_nop 0                                                    // 000000009F98: BF800000
	s_nop 0                                                    // 000000009F9C: BF800000
	s_nop 0                                                    // 000000009FA0: BF800000
	s_nop 0                                                    // 000000009FA4: BF800000
	s_nop 0                                                    // 000000009FA8: BF800000
	s_nop 0                                                    // 000000009FAC: BF800000
	s_nop 0                                                    // 000000009FB0: BF800000
	s_nop 0                                                    // 000000009FB4: BF800000
	s_nop 0                                                    // 000000009FB8: BF800000
	s_nop 0                                                    // 000000009FBC: BF800000
	s_nop 0                                                    // 000000009FC0: BF800000
	s_nop 0                                                    // 000000009FC4: BF800000
	s_nop 0                                                    // 000000009FC8: BF800000
	s_nop 0                                                    // 000000009FCC: BF800000
	s_nop 0                                                    // 000000009FD0: BF800000
	s_nop 0                                                    // 000000009FD4: BF800000
	s_nop 0                                                    // 000000009FD8: BF800000
	s_nop 0                                                    // 000000009FDC: BF800000
	s_nop 0                                                    // 000000009FE0: BF800000
	s_nop 0                                                    // 000000009FE4: BF800000
	s_nop 0                                                    // 000000009FE8: BF800000
	s_nop 0                                                    // 000000009FEC: BF800000
	s_nop 0                                                    // 000000009FF0: BF800000
	s_nop 0                                                    // 000000009FF4: BF800000
	s_nop 0                                                    // 000000009FF8: BF800000
	s_nop 0                                                    // 000000009FFC: BF800000

000000000000a000 <ds_cmpst_f64>:
	s_load_dwordx4 s[4:7], s[0:1], 0x0                         // 00000000A000: C00A0100 00000000
	s_load_dwordx2 s[2:3], s[0:1], 0x10                        // 00000000A008: C0060080 00000010
	v_lshlrev_b32_e32 v1, 3, v0                                // 00000000A010: 24020083
	v_lshlrev_b32_e32 v0, 4, v0                                // 00000000A014: 24000084
	s_waitcnt lgkmcnt(0)                                       // 00000000A018: BF8CC07F
	global_load_dwordx2 v[2:3], v1, s[6:7]                     // 00000000A01C: DC548000 02060001
	s_waitcnt vmcnt(0)                                         // 00000000A024: BF8C0F70
	ds_write_b64 v1, v[2:3]                                    // 00000000A028: D89A0000 00000201
	s_waitcnt lgkmcnt(0)                                       // 00000000A030: BF8CC07F
	s_barrier                                                  // 00000000A034: BF8A0000
	global_load_dwordx2 v[4:5], v1, s[2:3]                     // 00000000A038: DC548000 04020001
	global_load_dwordx2 v[6:7], v1, s[2:3] offset:2048         // 00000000A040: DC548800 06020001
	v_mov_b32_e32 v2, 0xdeadbeef                               // 00000000A048: 7E0402FF DEADBEEF
	v_mov_b32_e32 v3, v2                                       // 00000000A050: 7E060302
	s_waitcnt vmcnt(0)                                         // 00000000A054: BF8C0F70
	ds_cmpst_f64 v1, v[4:5], v[6:7]                            // 00000000A058: D8A20000 00060401
	s_waitcnt lgkmcnt(0)                                       // 00000000A060: BF8CC07F
	s_barrier                                                  // 00000000A064: BF8A0000
	ds_read_b64 v[4:5], v1                                     // 00000000A068: D8EC0000 04000001
	s_waitcnt lgkmcnt(0)                                       // 00000000A070: BF8CC07F
	global_store_dwordx4 v0, v[2:5], s[4:5]                    // 00000000A074: DC7C8000 00040200
	s_endpgm                                                   // 00000000A07C: BF810000
	s_nop 0                                                    // 00000000A080: BF800000
	s_nop 0                                                    // 00000000A084: BF800000
	s_nop 0                                                    // 00000000A088: BF800000
	s_nop 0                                                    // 00000000A08C: BF800000
	s_nop 0                                                    // 00000000A090: BF800000
	s_nop 0                                                    // 00000000A094: BF800000
	s_nop 0                                                    // 00000000A098: BF800000
	s_nop 0                                                    // 00000000A09C: BF800000
	s_nop 0                                                    // 00000000A0A0: BF800000
	s_nop 0                                                    // 00000000A0A4: BF800000
	s_nop 0                                                    // 00000000A0A8: BF800000
	s_nop 0                                                    // 00000000A0AC: BF800000
	s_nop 0                                                    // 00000000A0B0: BF800000
	s_nop 0                                                    // 00000000A0B4: BF800000
	s_nop 0                                                    // 00000000A0B8: BF800000
	s_nop 0                                                    // 00000000A0BC: BF800000
	s_nop 0                                                    // 00000000A0C0: BF800000
	s_nop 0                                                    // 00000000A0C4: BF800000
	s_nop 0                                                    // 00000000A0C8: BF800000
	s_nop 0                                                    // 00000000A0CC: BF800000
	s_nop 0                                                    // 00000000A0D0: BF800000
	s_nop 0                                                    // 00000000A0D4: BF800000
	s_nop 0                                                    // 00000000A0D8: BF800000
	s_nop 0                                                    // 00000000A0DC: BF800000
	s_nop 0                                                    // 00000000A0E0: BF800000
	s_nop 0                                                    // 00000000A0E4: BF800000
	s_nop 0                                                    // 00000000A0E8: BF800000
	s_nop 0                                                    // 00000000A0EC: BF800000
	s_nop 0                                                    // 00000000A0F0: BF800000
	s_nop 0                                                    // 00000000A0F4: BF800000
	s_nop 0                                                    // 00000000A0F8: BF800000
	s_nop 0                                                    // 00000000A0FC: BF800000

000000000000a100 <ds_exchange2>:
	s_load_dwordx4 s[4:7], s[0:1], 0x0                         // 00000000A100: C00A0100 00000000
	v_lshlrev_b32_e32 v1, 2, v0                                // 00000000A108: 24020082
	v_cmp_gt_u32_e32 vcc, 64, v0                               // 00000000A10C: 7D9800C0
	s_waitcnt lgkmcnt(0)                                       // 00000000A110: BF8CC07F
	global_load_dword v2, v1, s[6:7]                           // 00000000A114: DC508000 02060001
	global_load_dword v3, v1, s[6:7] offset:1024               // 00000000A11C: DC508400 03060001
	s_waitcnt vmcnt(0)                                         // 00000000A124: BF8C0F70
	ds_write2st64_b32 v1, v2, v3 offset1:4                     // 00000000A128: D81E0400 00030201
	v_lshlrev_b32_e32 v2, 4, v0                                // 00000000A130: 24040084
	s_waitcnt lgkmcnt(0)                                       // 00000000A134: BF8CC07F
	s_barrier                                                  // 00000000A138: BF8A0000
	s_and_saveexec_b64 s[2:3], vcc                             // 00000000A13C: BE82206A
	s_cbranch_execz 14                                         // 00000000A140: BF88000E <ds_exchange2+0x7c>
	s_load_dwordx2 s[0:1], s[0:1], 0x10                        // 00000000A144: C0060000 00000010
	v_add_u32_e32 v5, v1, v1                                   // 00000000A14C: 680A0301
	s_waitcnt lgkmcnt(0)                                       // 00000000A150: BF8CC07F
	global_load_dword v3, v1, s[0:1]                           // 00000000A154: DC508000 03000001
	global_load_dword v4, v1, s[0:1] offset:1024               // 00000000A15C: DC508400 04000001
	s_waitcnt vmcnt(0)                                         // 00000000A164: BF8C0F70
	ds_wrxchg2_rtn_b32 v[4:5], v5, v3, v4 offset1:1            // 00000000A168: D85C0100 04040305
	s_waitcnt lgkmcnt(0)                                       // 00000000A170: BF8CC07F
	global_store_dwordx2 v2, v[4:5], s[4:5]                    // 00000000A174: DC748000 00040402
	s_or_b64 exec, exec, s[2:3]                                // 00000000A17C: 87FE027E
	s_barrier                                                  // 00000000A180: BF8A0000
	s_and_saveexec_b64 s[0:1], vcc                             // 00000000A184: BE80206A
	s_cbranch_execz 7                                          // 00000000A188: BF880007 <ds_exchange2+0xa8>
	v_lshl_add_u32 v0, v0, 2, v1                               // 00000000A18C: D1FD0000 04050500
	ds_read_b64 v[0:1], v0                                     // 00000000A194: D8EC0000 00000000
	s_waitcnt lgkmcnt(0)                                       // 00000000A19C: BF8CC07F
	global_store_dwordx2 v2, v[0:1], s[4:5] offset:8           // 00000000A1A0: DC748008 00040002
	s_endpgm                                                   // 00000000A1A8: BF810000
	s_nop 0                                                    // 00000000A1AC: BF800000
	s_nop 0                                                    // 00000000A1B0: BF800000
	s_nop 0                                                    // 00000000A1B4: BF800000
	s_nop 0                                                    // 00000000A1B8: BF800000
	s_nop 0                                                    // 00000000A1BC: BF800000
	s_nop 0                                                    // 00000000A1C0: BF800000
	s_nop 0                                                    // 00000000A1C4: BF800000
	s_nop 0                                                    // 00000000A1C8: BF800000
	s_nop 0                                                    // 00000000A1CC: BF800000
	s_nop 0                                                    // 00000000A1D0: BF800000
	s_nop 0                                                    // 00000000A1D4: BF800000
	s_nop 0                                                    // 00000000A1D8: BF800000
	s_nop 0                                                    // 00000000A1DC: BF800000
	s_nop 0                                                    // 00000000A1E0: BF800000
	s_nop 0                                                    // 00000000A1E4: BF800000
	s_nop 0                                                    // 00000000A1E8: BF800000
	s_nop 0                                                    // 00000000A1EC: BF800000
	s_nop 0                                                    // 00000000A1F0: BF800000
	s_nop 0                                                    // 00000000A1F4: BF800000
	s_nop 0                                                    // 00000000A1F8: BF800000
	s_nop 0                                                    // 00000000A1FC: BF800000

000000000000a200 <ds_exchange2_st64>:
	s_load_dwordx4 s[4:7], s[0:1], 0x0                         // 00000000A200: C00A0100 00000000
	v_lshlrev_b32_e32 v1, 3, v0                                // 00000000A208: 24020083
	v_cmp_gt_u32_e32 vcc, 64, v0                               // 00000000A20C: 7D9800C0
	s_waitcnt lgkmcnt(0)                                       // 00000000A210: BF8CC07F
	global_load_dwordx2 v[2:3], v1, s[6:7]                     // 00000000A214: DC548000 02060001
	s_waitcnt vmcnt(0)                                         // 00000000A21C: BF8C0F70
	ds_write_b64 v1, v[2:3]                                    // 00000000A220: D89A0000 00000201
	v_lshlrev_b32_e32 v2, 5, v0                                // 00000000A228: 24040085
	s_waitcnt lgkmcnt(0)                                       // 00000000A22C: BF8CC07F
	s_barrier                                                  // 00000000A230: BF8A0000
	s_and_saveexec_b64 s[2:3], vcc                             // 00000000A234: BE82206A
	s_cbranch_execz 15                                         // 00000000A238: BF88000F <ds_exchange2_st64+0x78>
	s_load_dwordx2 s[0:1], s[0:1], 0x10                        // 00000000A23C: C0060000 00000010
	v_lshlrev_b32_e32 v0, 1, v0                                // 00000000A244: 24000081
	v_lshlrev_b32_e32 v0, 2, v0                                // 00000000A248: 24000082
	s_waitcnt lgkmcnt(0)                                       // 00000000A24C: BF8CC07F
	global_load_dwordx2 v[4:5], v0, s[0:1]                     // 00000000A250: DC548000 04000000
	global_load_dwordx2 v[6:7], v0, s[0:1] offset:2048         // 00000000A258: DC548800 06000000
	s_waitcnt vmcnt(0)                                         // 00000000A260: BF8C0F70
	ds_wrxchg2st64_rtn_b64 v[4:7], v1, v[4:5], v[6:7] offset1:1// 00000000A264: D8DE0100 04060401
	s_waitcnt lgkmcnt(0)                                       // 00000000A26C: BF8CC07F
	global_store_dwordx4 v2, v[4:7], s[4:5]                    // 00000000A270: DC7C8000 00040402
	s_or_b64 exec, exec, s[2:3]                                // 00000000A278: 87FE027E
	s_barrier                                                  // 00000000A27C: BF8A0000
	s_and_saveexec_b64 s[0:1], vcc                             // 00000000A280: BE80206A
	s_cbranch_execz 5                                          // 00000000A284: BF880005 <ds_exchange2_st64+0x9c>
	ds_read2st64_b64 v[4:7], v1 offset1:1                      // 00000000A288: D8F00100 04000001
	s_waitcnt lgkmcnt(0)                                       // 00000000A290: BF8CC07F
	global_store_dwordx4 v2, v[4:7], s[4:5] offset:16          // 00000000A294: DC7C8010 00040402
	s_endpgm                                                   // 00000000A29C: BF810000
	s_nop 0                                                    // 00000000A2A0: BF800000
	s_nop 0                                                    // 00000000A2A4: BF800000
	s_nop 0                                                    // 00000000A2A8: BF800000
	s_nop 0                                                    // 00000000A2AC: BF800000
	s_nop 0                                                    // 00000000A2B0: BF800000
	s_nop 0                                                    // 00000000A2B4: BF800000
	s_nop 0                                                    // 00000000A2B8: BF800000
	s_nop 0                                                    // 00000000A2BC: BF800000
	s_nop 0                                                    // 00000000A2C0: BF800000
	s_nop 0                                                    // 00000000A2C4: BF800000
	s_nop 0                                                    // 00000000A2C8: BF800000
	s_nop 0                                                    // 00000000A2CC: BF800000
	s_nop 0                                                    // 00000000A2D0: BF800000
	s_nop 0                                                    // 00000000A2D4: BF800000
	s_nop 0                                                    // 00000000A2D8: BF800000
	s_nop 0                                                    // 00000000A2DC: BF800000
	s_nop 0                                                    // 00000000A2E0: BF800000
	s_nop 0                                                    // 00000000A2E4: BF800000
	s_nop 0                                                    // 00000000A2E8: BF800000
	s_nop 0                                                    // 00000000A2EC: BF800000
	s_nop 0                                                    // 00000000A2F0: BF800000
	s_nop 0                                                    // 00000000A2F4: BF800000
	s_nop 0                                                    // 00000000A2F8: BF800000
	s_nop 0                                                    // 00000000A2FC: BF800000

000000000000a300 <ds_contention>:
	v_cmp_eq_u32_e32 vcc, 0, v0                                // 00000000A300: 7D940080
	s_and_saveexec_b64 s[2:3], vcc                             // 00000000A304: BE82206A
	s_cbranch_execz 8                                          // 00000000A308: BF880008 <ds_contention+0x2c>
	v_mov_b32_e32 v2, 0                                        // 00000000A30C: 7E040280
	v_mov_b32_e32 v3, v2                                       // 00000000A310: 7E060302
	v_mov_b32_e32 v1, 0xff800000                               // 00000000A314: 7E0202FF FF800000
	ds_write_b64 v2, v[2:3]                                    // 00000000A31C: D89A0000 00000202
	ds_write_b32 v2, v1 offset:8                               // 00000000A324: D81A0008 00000102
	s_or_b64 exec, exec, s[2:3]                                // 00000000A32C: 87FE027E
	s_load_dwordx4 s[4:7], s[0:1], 0x0                         // 00000000A330: C00A0100 00000000
	s_load_dwordx2 s[2:3], s[0:1], 0x10                        // 00000000A338: C0060080 00000010
	s_waitcnt lgkmcnt(0)                                       // 00000000A340: BF8CC07F
	s_barrier                                                  // 00000000A344: BF8A0000
	v_lshlrev_b32_e32 v4, 2, v0                                // 00000000A348: 24080082
	s_load_dword s0, s[2:3], 0x0                               // 00000000A34C: C0020001 00000000
	global_load_dword v5, v4, s[6:7]                           // 00000000A354: DC508000 05060004
	v_mov_b32_e32 v1, 0                                        // 00000000A35C: 7E020280
	v_mov_b32_e32 v6, 8                                        // 00000000A360: 7E0C0288
	s_waitcnt lgkmcnt(0)                                       // 00000000A364: BF8CC07F
	v_mov_b32_e32 v0, s0                                       // 00000000A368: 7E000200
	s_waitcnt vmcnt(0)                                         // 00000000A36C: BF8C0F70
	ds_inc_rtn_u64 v[2:3], v1, v[0:1]                          // 00000000A370: D8C60000 02000001
	ds_max_rtn_f32 v7, v6, v5                                  // 00000000A378: D8660000 07000506
	s_waitcnt lgkmcnt(0)                                       // 00000000A380: BF8CC07F
	global_store_dword v4, v2, s[4:5]                          // 00000000A384: DC708000 00040204
	global_store_dword v4, v7, s[4:5] offset:1024              // 00000000A38C: DC708400 00040704
	s_barrier                                                  // 00000000A394: BF8A0000
	s_and_saveexec_b64 s[0:1], vcc                             // 00000000A398: BE80206A
	s_cbranch_execz 7                                          // 00000000A39C: BF880007 <ds_contention+0xbc>
	ds_read_b64 v[2:3], v1                                     // 00000000A3A0: D8EC0000 02000001
	ds_read_b32 v4, v1 offset:8                                // 00000000A3A8: D86C0008 04000001
	s_waitcnt lgkmcnt(0)                                       // 00000000A3B0: BF8CC07F
	global_store_dwordx3 v1, v[2:4], s[4:5] offset:2048        // 00000000A3B4: DC788800 00040201
	s_endpgm                                                   // 00000000A3BC: BF810000
	s_nop 0                                                    // 00000000A3C0: BF800000
	s_nop 0                                                    // 00000000A3C4: BF800000
	s_nop 0                                                    // 00000000A3C8: BF800000
	s_nop 0                                                    // 00000000A3CC: BF800000
	s_nop 0                                                    // 00000000A3D0: BF800000
	s_nop 0                                                    // 00000000A3D4: BF800000
	s_nop 0                                                    // 00000000A3D8: BF800000
	s_nop 0                                                    // 00000000A3DC: BF800000
	s_nop 0                                                    // 00000000A3E0: BF800000
	s_nop 0                                                    // 00000000A3E4: BF800000
	s_nop 0                                                    // 00000000A3E8: BF800000
	s_nop 0                                                    // 00000000A3EC: BF800000
	s_nop 0                                                    // 00000000A3F0: BF800000
	s_nop 0                                                    // 00000000A3F4: BF800000
	s_nop 0                                                    // 00000000A3F8: BF800000
	s_nop 0                                                    // 00000000A3FC: BF800000

000000000000a400 <permutes>:
	s_load_dword s3, s[0:1], 0x2c                              // 00000000A400: C00200C0 0000002C
	s_load_dwordx2 s[4:5], s[0:1], 0x10                        // 00000000A408: C0060100 00000010
	v_mov_b32_e32 v1, 0x5555                                   // 00000000A410: 7E0202FF 00005555
	s_waitcnt lgkmcnt(0)                                       // 00000000A418: BF8CC07F
	s_and_b32 s3, s3, 0xffff                                   // 00000000A41C: 8603FF03 0000FFFF
	s_mul_i32 s2, s2, s3                                       // 00000000A424: 92020302
	v_add_u32_e32 v2, s2, v0                                   // 00000000A428: 68040002
	v_ashrrev_i32_e32 v3, 31, v2                               // 00000000A42C: 2206049F
	v_lshlrev_b64 v[6:7], 2, v[2:3]                            // 00000000A430: D28F0006 00020482
	v_lshl_add_u64 v[4:5], s[4:5], 0, v[6:7]                   // 00000000A438: D2080004 04190004
	s_load_dwordx4 s[4:7], s[0:1], 0x0                         // 00000000A440: C00A0100 00000000
	global_load_dword v5, v[4:5], off                          // 00000000A448: DC508000 057F0004
	s_waitcnt vmcnt(0)                                         // 00000000A450: BF8C0F70
	v_mov_b32_e32 v4, 0x5555                                   // 00000000A454: 7E0802FF 00005555
	s_waitcnt lgkmcnt(0)                                       // 00000000A45C: BF8CC07F
	v_lshl_add_u64 v[6:7], s[6:7], 0, v[6:7]                   // 00000000A460: D2080006 04190006
	global_load_dword v6, v[6:7], off                          // 00000000A468: DC508000 067F0006
	s_waitcnt vmcnt(0)                                         // 00000000A470: BF8C0F70
	v_and_b32_e32 v6, 1, v6                                    // 00000000A474: 260C0C81
	v_cmp_eq_u32_e32 vcc, 1, v6                                // 00000000A478: 7D940C81
	v_mov_b32_e32 v6, 0x5555                                   // 00000000A47C: 7E0C02FF 00005555
	s_and_saveexec_b64 s[2:3], vcc                             // 00000000A484: BE82206A
	s_cbranch_execz 12                                         // 00000000A488: BF88000C <permutes+0xbc>
	v_mad_u32_u24 v4, v0, 20, 12                               // 00000000A48C: D1C30004 02312900
	v_mad_u32_u24 v0, v0, 28, 4                                // 00000000A494: D1C30000 02113900
	v_and_b32_e32 v4, 0xfc, v4                                 // 00000000A49C: 260808FF 000000FC
	v_and_b32_e32 v0, 0xfc, v0                                 // 00000000A4A4: 260000FF 000000FC
	ds_permute_b32 v6, v4, v5                                  // 00000000A4AC: D87C0000 06000504
	ds_bpermute_b32 v4, v0, v5                                 // 00000000A4B4: D87E0000 04000500
	s_or_b64 exec, exec, s[2:3]                                // 00000000A4BC: 87FE027E
	s_load_dword s0, s[0:1], 0x18                              // 00000000A4C0: C0020000 00000018
	v_lshl_add_u64 v[8:9], v[2:3], 2, s[4:5]                   // 00000000A4C8: D2080008 00110502
	s_waitcnt lgkmcnt(0)                                       // 00000000A4D0: BF8CC07F
	global_store_dword v[8:9], v6, off                         // 00000000A4D4: DC708000 007F0608
	s_add_i32 s2, s0, s0                                       // 00000000A4DC: 81020000
	v_add_u32_e32 v2, s2, v2                                   // 00000000A4E0: 68040402
	s_ashr_i32 s1, s0, 31                                      // 00000000A4E4: 90019F00
	v_ashrrev_i32_e32 v3, 31, v2                               // 00000000A4E8: 2206049F
	v_lshl_add_u64 v[6:7], s[0:1], 2, v[8:9]                   // 00000000A4EC: D2080006 04210400
	v_lshl_add_u64 v[2:3], v[2:3], 2, s[4:5]                   // 00000000A4F4: D2080002 00110502
	global_store_dword v[6:7], v4, off                         // 00000000A4FC: DC708000 007F0406
	global_store_dword v[2:3], v1, off                         // 00000000A504: DC708000 007F0102
	s_endpgm                                                   // 00000000A50C: BF810000
	s_nop 0                                                    // 00000000A510: BF800000
	s_nop 0                                                    // 00000000A514: BF800000
	s_nop 0                                                    // 00000000A518: BF800000
	s_nop 0                                                    // 00000000A51C: BF800000
	s_nop 0                                                    // 00000000A520: BF800000
	s_nop 0                                                    // 00000000A524: BF800000
	s_nop 0                                                    // 00000000A528: BF800000
	s_nop 0                                                    // 00000000A52C: BF800000
	s_nop 0                                                    // 00000000A530: BF800000
	s_nop 0                                                    // 00000000A534: BF800000
	s_nop 0                                                    // 00000000A538: BF800000
	s_nop 0                                                    // 00000000A53C: BF800000
	s_nop 0                                                    // 00000000A540: BF800000
	s_nop 0                                                    // 00000000A544: BF800000
	s_nop 0                                                    // 00000000A548: BF800000
	s_nop 0                                                    // 00000000A54C: BF800000
	s_nop 0                                                    // 00000000A550: BF800000
	s_nop 0                                                    // 00000000A554: BF800000
	s_nop 0                                                    // 00000000A558: BF800000
	s_nop 0                                                    // 00000000A55C: BF800000
	s_nop 0                                                    // 00000000A560: BF800000
	s_nop 0                                                    // 00000000A564: BF800000
	s_nop 0                                                    // 00000000A568: BF800000
	s_nop 0                                                    // 00000000A56C: BF800000
	s_nop 0                                                    // 00000000A570: BF800000
	s_nop 0                                                    // 00000000A574: BF800000
	s_nop 0                                                    // 00000000A578: BF800000
	s_nop 0                                                    // 00000000A57C: BF800000
	s_nop 0                                                    // 00000000A580: BF800000
	s_nop 0                                                    // 00000000A584: BF800000
	s_nop 0                                                    // 00000000A588: BF800000
	s_nop 0                                                    // 00000000A58C: BF800000
	s_nop 0                                                    // 00000000A590: BF800000
	s_nop 0                                                    // 00000000A594: BF800000
	s_nop 0                                                    // 00000000A598: BF800000
	s_nop 0                                                    // 00000000A59C: BF800000
	s_nop 0                                                    // 00000000A5A0: BF800000
	s_nop 0                                                    // 00000000A5A4: BF800000
	s_nop 0                                                    // 00000000A5A8: BF800000
	s_nop 0                                                    // 00000000A5AC: BF800000
	s_nop 0                                                    // 00000000A5B0: BF800000
	s_nop 0                                                    // 00000000A5B4: BF800000
	s_nop 0                                                    // 00000000A5B8: BF800000
	s_nop 0                                                    // 00000000A5BC: BF800000
	s_nop 0                                                    // 00000000A5C0: BF800000
	s_nop 0                                                    // 00000000A5C4: BF800000
	s_nop 0                                                    // 00000000A5C8: BF800000
	s_nop 0                                                    // 00000000A5CC: BF800000
	s_nop 0                                                    // 00000000A5D0: BF800000
	s_nop 0                                                    // 00000000A5D4: BF800000
	s_nop 0                                                    // 00000000A5D8: BF800000
	s_nop 0                                                    // 00000000A5DC: BF800000
	s_nop 0                                                    // 00000000A5E0: BF800000
	s_nop 0                                                    // 00000000A5E4: BF800000
	s_nop 0                                                    // 00000000A5E8: BF800000
	s_nop 0                                                    // 00000000A5EC: BF800000
	s_nop 0                                                    // 00000000A5F0: BF800000
	s_nop 0                                                    // 00000000A5F4: BF800000
	s_nop 0                                                    // 00000000A5F8: BF800000
	s_nop 0                                                    // 00000000A5FC: BF800000

000000000000a600 <ds_tr6>:
	s_load_dwordx4 s[4:7], s[0:1], 0x0                         // 00000000A600: C00A0100 00000000
	s_movk_i32 s2, 0x300                                       // 00000000A608: B0020300
	v_cmp_gt_u32_e32 vcc, s2, v0                               // 00000000A60C: 7D980002
	s_and_saveexec_b64 s[2:3], vcc                             // 00000000A610: BE82206A
	s_cbranch_execz 162                                        // 00000000A614: BF8800A2 <ds_tr6+0x2a0>
	s_load_dword s0, s[0:1], 0x2c                              // 00000000A618: C0020000 0000002C
	s_movk_i32 s1, 0x2ff                                       // 00000000A620: B00102FF
	v_cmp_ne_u32_e32 vcc, s1, v0                               // 00000000A624: 7D9A0001
	s_mov_b64 s[8:9], -1                                       // 00000000A628: BE8801C1
	v_mov_b32_e32 v1, v0                                       // 00000000A62C: 7E020300
	s_waitcnt lgkmcnt(0)                                       // 00000000A630: BF8CC07F
	s_and_b32 s12, s0, 0xffff                                  // 00000000A634: 860CFF00 0000FFFF
	s_cmp_eq_u32 s12, 1                                        // 00000000A63C: BF06810C
	s_cselect_b64 s[0:1], -1, 0                                // 00000000A640: 858080C1
	s_and_b64 s[10:11], vcc, s[0:1]                            // 00000000A644: 868A006A
	s_and_saveexec_b64 s[0:1], s[10:11]                        // 00000000A648: BE80200A
	s_cbranch_execz 124                                        // 00000000A64C: BF88007C <ds_tr6+0x240>
	v_sub_u32_e32 v2, 0x2fe, v0                                // 00000000A650: 6A0400FF 000002FE
	v_lshrrev_b32_e32 v1, 1, v2                                // 00000000A658: 20020481
	v_add_u32_e32 v1, 1, v1                                    // 00000000A65C: 68020281
	v_cmp_lt_u32_e32 vcc, 13, v2                               // 00000000A660: 7D92048D
	v_mov_b32_e32 v2, 0                                        // 00000000A664: 7E040280
	s_and_saveexec_b64 s[8:9], vcc                             // 00000000A668: BE88206A
	s_cbranch_execz 84                                         // 00000000A66C: BF880054 <ds_tr6+0x1c0>
	v_and_b32_e32 v4, -8, v1                                   // 00000000A670: 260802C8
	v_lshlrev_b32_e32 v5, 2, v0                                // 00000000A674: 240A0082
	s_mov_b32 s13, 0                                           // 00000000A678: BE8D0080
	s_mov_b64 s[10:11], 0                                      // 00000000A67C: BE8A0180
	v_mov_b32_e32 v3, 0                                        // 00000000A680: 7E060280
	v_add_u32_e32 v2, s13, v0                                  // 00000000A684: 6804000D
	v_mov_b32_e32 v7, v3                                       // 00000000A688: 7E0E0303
	v_mov_b32_e32 v9, v3                                       // 00000000A68C: 7E120303
	v_mov_b32_e32 v11, v3                                      // 00000000A690: 7E160303
	v_mov_b32_e32 v13, v3                                      // 00000000A694: 7E1A0303
	v_mov_b32_e32 v15, v3                                      // 00000000A698: 7E1E0303
	v_mov_b32_e32 v17, v3                                      // 00000000A69C: 7E220303
	v_lshl_add_u64 v[18:19], v[2:3], 2, s[6:7]                 // 00000000A6A0: D2080012 00190502
	v_add_u32_e32 v6, 2, v2                                    // 00000000A6A8: 680C0482
	v_add_u32_e32 v8, 4, v2                                    // 00000000A6AC: 68100484
	v_add_u32_e32 v10, 6, v2                                   // 00000000A6B0: 68140486
	v_add_u32_e32 v12, 8, v2                                   // 00000000A6B4: 68180488
	v_add_u32_e32 v14, 10, v2                                  // 00000000A6B8: 681C048A
	v_add_u32_e32 v16, 12, v2                                  // 00000000A6BC: 6820048C
	v_add_u32_e32 v2, 14, v2                                   // 00000000A6C0: 6804048E
	v_lshl_add_u64 v[6:7], v[6:7], 2, s[6:7]                   // 00000000A6C4: D2080006 00190506
	v_lshl_add_u64 v[8:9], v[8:9], 2, s[6:7]                   // 00000000A6CC: D2080008 00190508
	v_lshl_add_u64 v[10:11], v[10:11], 2, s[6:7]               // 00000000A6D4: D208000A 0019050A
	v_lshl_add_u64 v[12:13], v[12:13], 2, s[6:7]               // 00000000A6DC: D208000C 0019050C
	v_lshl_add_u64 v[14:15], v[14:15], 2, s[6:7]               // 00000000A6E4: D208000E 0019050E
	v_lshl_add_u64 v[16:17], v[16:17], 2, s[6:7]               // 00000000A6EC: D2080010 00190510
	v_lshl_add_u64 v[20:21], v[2:3], 2, s[6:7]                 // 00000000A6F4: D2080014 00190502
	global_load_dwordx2 v[22:23], v[18:19], off                // 00000000A6FC: DC548000 167F0012
	global_load_dwordx2 v[24:25], v[6:7], off                  // 00000000A704: DC548000 187F0006
	global_load_dwordx2 v[26:27], v[8:9], off                  // 00000000A70C: DC548000 1A7F0008
	global_load_dwordx2 v[28:29], v[10:11], off                // 00000000A714: DC548000 1C7F000A
	global_load_dwordx2 v[30:31], v[12:13], off                // 00000000A71C: DC548000 1E7F000C
	global_load_dwordx2 v[32:33], v[14:15], off                // 00000000A724: DC548000 207F000E
	global_load_dwordx2 v[34:35], v[16:17], off                // 00000000A72C: DC548000 227F0010
	global_load_dwordx2 v[36:37], v[20:21], off                // 00000000A734: DC548000 247F0014
	v_add_u32_e32 v4, -8, v4                                   // 00000000A73C: 680808C8
	s_add_i32 s13, s13, 16                                     // 00000000A740: 810D900D
	v_cmp_eq_u32_e32 vcc, 0, v4                                // 00000000A744: 7D940880
	v_mov_b32_e32 v2, s13                                      // 00000000A748: 7E04020D
	s_or_b64 s[10:11], vcc, s[10:11]                           // 00000000A74C: 878A0A6A
	s_waitcnt vmcnt(7)                                         // 00000000A750: BF8C0F77
	ds_write2_b32 v5, v22, v23 offset1:1                       // 00000000A754: D81C0100 00171605
	s_waitcnt vmcnt(6)                                         // 00000000A75C: BF8C0F76
	ds_write2_b32 v5, v24, v25 offset0:2 offset1:3             // 00000000A760: D81C0302 00191805
	s_waitcnt vmcnt(5)                                         // 00000000A768: BF8C0F75
	ds_write2_b32 v5, v26, v27 offset0:4 offset1:5             // 00000000A76C: D81C0504 001B1A05
	s_waitcnt vmcnt(4)                                         // 00000000A774: BF8C0F74
	ds_write2_b32 v5, v28, v29 offset0:6 offset1:7             // 00000000A778: D81C0706 001D1C05
	s_waitcnt vmcnt(3)                                         // 00000000A780: BF8C0F73
	ds_write2_b32 v5, v30, v31 offset0:8 offset1:9             // 00000000A784: D81C0908 001F1E05
	s_waitcnt vmcnt(2)                                         // 00000000A78C: BF8C0F72
	ds_write2_b32 v5, v32, v33 offset0:10 offset1:11           // 00000000A790: D81C0B0A 00212005
	s_waitcnt vmcnt(1)                                         // 00000000A798: BF8C0F71
	ds_write2_b32 v5, v34, v35 offset0:12 offset1:13           // 00000000A79C: D81C0D0C 00232205
	s_waitcnt vmcnt(0)                                         // 00000000A7A4: BF8C0F70
	ds_write2_b32 v5, v36, v37 offset0:14 offset1:15           // 00000000A7A8: D81C0F0E 00252405
	v_add_u32_e32 v5, 64, v5                                   // 00000000A7B0: 680A0AC0
	s_andn2_b64 exec, exec, s[10:11]                           // 00000000A7B4: 89FE0A7E
	s_cbranch_execnz 65458                                     // 00000000A7B8: BF89FFB2 <ds_tr6+0x84>
	s_or_b64 exec, exec, s[10:11]                              // 00000000A7BC: 87FE0A7E
	s_or_b64 exec, exec, s[8:9]                                // 00000000A7C0: 87FE087E
	v_and_b32_e32 v3, 7, v1                                    // 00000000A7C4: 26060287
	v_cmp_ne_u32_e32 vcc, 0, v3                                // 00000000A7C8: 7D9A0680
	s_and_saveexec_b64 s[8:9], vcc                             // 00000000A7CC: BE88206A
	s_cbranch_execz 19                                         // 00000000A7D0: BF880013 <ds_tr6+0x220>
	v_add_u32_e32 v2, v0, v2                                   // 00000000A7D4: 68040500
	v_lshlrev_b32_e32 v1, 2, v2                                // 00000000A7D8: 24020482
	v_lshlrev_b32_e32 v4, 2, v3                                // 00000000A7DC: 24080682
	s_mov_b64 s[10:11], 0                                      // 00000000A7E0: BE8A0180
	v_mov_b32_e32 v3, 0                                        // 00000000A7E4: 7E060280
	v_lshl_add_u64 v[6:7], v[2:3], 2, s[6:7]                   // 00000000A7E8: D2080006 00190502
	global_load_dwordx2 v[6:7], v[6:7], off                    // 00000000A7F0: DC548000 067F0006
	v_add_u32_e32 v4, -4, v4                                   // 00000000A7F8: 680808C4
	v_cmp_eq_u32_e32 vcc, 0, v4                                // 00000000A7FC: 7D940880
	v_add_u32_e32 v2, 2, v2                                    // 00000000A800: 68040482
	s_or_b64 s[10:11], vcc, s[10:11]                           // 00000000A804: 878A0A6A
	s_waitcnt vmcnt(0)                                         // 00000000A808: BF8C0F70
	ds_write2_b32 v1, v6, v7 offset1:1                         // 00000000A80C: D81C0100 00070601
	v_add_u32_e32 v1, 8, v1                                    // 00000000A814: 68020288
	s_andn2_b64 exec, exec, s[10:11]                           // 00000000A818: 89FE0A7E
	s_cbranch_execnz 65522                                     // 00000000A81C: BF89FFF2 <ds_tr6+0x1e8>
	s_or_b64 exec, exec, s[8:9]                                // 00000000A820: 87FE087E
	v_sub_u32_e32 v2, 0x300, v0                                // 00000000A824: 6A0400FF 00000300
	v_and_b32_e32 v3, 0x3fe, v2                                // 00000000A82C: 260604FF 000003FE
	v_cmp_ne_u32_e32 vcc, v2, v3                               // 00000000A834: 7D9A0702
	v_add_u32_e32 v1, v0, v3                                   // 00000000A838: 68020700
	s_orn2_b64 s[8:9], vcc, exec                               // 00000000A83C: 8A887E6A
	s_or_b64 exec, exec, s[0:1]                                // 00000000A840: 87FE007E
	s_and_b64 exec, exec, s[8:9]                               // 00000000A844: 86FE087E
	s_cbranch_execz 21                                         // 00000000A848: BF880015 <ds_tr6+0x2a0>
	v_lshlrev_b32_e32 v2, 2, v1                                // 00000000A84C: 24040282
	v_mov_b32_e32 v3, 0                                        // 00000000A850: 7E060280
	s_mov_b32 s1, 0                                            // 00000000A854: BE810080
	v_lshl_add_u64 v[4:5], s[6:7], 0, v[2:3]                   // 00000000A858: D2080004 04090006
	s_lshl_b32 s0, s12, 2                                      // 00000000A860: 8E00820C
	s_mov_b64 s[6:7], 0                                        // 00000000A864: BE860180
	s_movk_i32 s8, 0x2ff                                       // 00000000A868: B00802FF
	global_load_dword v3, v[4:5], off                          // 00000000A86C: DC508000 037F0004
	v_add_u32_e32 v1, s12, v1                                  // 00000000A874: 6802020C
	v_cmp_lt_u32_e32 vcc, s8, v1                               // 00000000A878: 7D920208
	v_lshl_add_u64 v[4:5], v[4:5], 0, s[0:1]                   // 00000000A87C: D2080004 00010104
	s_or_b64 s[6:7], vcc, s[6:7]                               // 00000000A884: 8786066A
	s_waitcnt vmcnt(0)                                         // 00000000A888: BF8C0F70
	ds_write_b32 v2, v3                                        // 00000000A88C: D81A0000 00000302
	v_add_u32_e32 v2, s0, v2                                   // 00000000A894: 68040400
	s_andn2_b64 exec, exec, s[6:7]                             // 00000000A898: 89FE067E
	s_cbranch_execnz 65523                                     // 00000000A89C: BF89FFF3 <ds_tr6+0x26c>
	s_or_b64 exec, exec, s[2:3]                                // 00000000A8A0: 87FE027E
	v_mul_u32_u24_e32 v1, 5, v0                                // 00000000A8A4: 10020085
	v_mul_u32_u24_e32 v0, 3, v0                                // 00000000A8A8: 10000083
	v_and_b32_e32 v1, 63, v1                                   // 00000000A8AC: 260202BF
	v_lshlrev_b32_e32 v0, 2, v0                                // 00000000A8B0: 24000082
	s_waitcnt lgkmcnt(0)                                       // 00000000A8B4: BF8CC07F
	s_barrier                                                  // 00000000A8B8: BF8A0000
	v_mul_u32_u24_e32 v1, 12, v1                               // 00000000A8BC: 1002028C
	ds_read_b96_tr_b6 v[2:4], v1                               // 00000000A8C0: D9C20000 02000001
	s_waitcnt lgkmcnt(0)                                       // 00000000A8C8: BF8CC07F
	global_store_dwordx3 v0, v[2:4], s[4:5]                    // 00000000A8CC: DC788000 00040200
	s_endpgm                                                   // 00000000A8D4: BF810000
	s_nop 0                                                    // 00000000A8D8: BF800000
	s_nop 0                                                    // 00000000A8DC: BF800000
	s_nop 0                                                    // 00000000A8E0: BF800000
	s_nop 0                                                    // 00000000A8E4: BF800000
	s_nop 0                                                    // 00000000A8E8: BF800000
	s_nop 0                                                    // 00000000A8EC: BF800000
	s_nop 0                                                    // 00000000A8F0: BF800000
	s_nop 0                                                    // 00000000A8F4: BF800000
	s_nop 0                                                    // 00000000A8F8: BF800000
	s_nop 0                                                    // 00000000A8FC: BF800000

000000000000a900 <atomic_inc_dec_x2>:
	s_load_dwordx4 s[4:7], s[0:1], 0x0                         // 00000000A900: C00A0100 00000000
	s_load_dwordx2 s[2:3], s[0:1], 0x10                        // 00000000A908: C0060080 00000010
	v_lshlrev_b32_e32 v6, 3, v0                                // 00000000A910: 240C0083
	v_mov_b32_e32 v7, 0                                        // 00000000A914: 7E0E0280
	v_cmp_lt_u32_e32 vcc, 63, v0                               // 00000000A918: 7D9200BF
	s_waitcnt lgkmcnt(0)                                       // 00000000A91C: BF8CC07F
	global_load_dword v1, v6, s[6:7]                           // 00000000A920: DC508000 01060006
	v_lshl_add_u64 v[4:5], s[4:5], 0, v[6:7]                   // 00000000A928: D2080004 04190004
	s_waitcnt vmcnt(0)                                         // 00000000A930: BF8C0F70
	global_store_dword v6, v1, s[4:5]                          // 00000000A934: DC708000 00040106
	global_load_dword v1, v6, s[6:7] offset:4                  // 00000000A93C: DC508004 01060006
	s_waitcnt vmcnt(0)                                         // 00000000A944: BF8C0F70
	global_store_dword v6, v1, s[4:5] offset:4                 // 00000000A948: DC708004 00040106
	global_load_dwordx2 v[2:3], v6, s[2:3]                     // 00000000A950: DC548000 02020006
	s_and_saveexec_b64 s[0:1], vcc                             // 00000000A958: BE80206A
	s_xor_b64 s[0:1], exec, s[0:1]                             // 00000000A95C: 8880007E
	s_cbranch_execnz 7                                         // 00000000A960: BF890007 <atomic_inc_dec_x2+0x80>
	s_andn2_saveexec_b64 s[0:1], s[0:1]                        // 00000000A964: BE802300
	s_cbranch_execnz 27                                        // 00000000A968: BF89001B <atomic_inc_dec_x2+0xd8>
	s_or_b64 exec, exec, s[0:1]                                // 00000000A96C: 87FE007E
	s_waitcnt vmcnt(0)                                         // 00000000A970: BF8C0F70
	global_store_dwordx2 v[4:5], v[2:3], off offset:2048       // 00000000A974: DC748800 007F0204
	s_endpgm                                                   // 00000000A97C: BF810000
	s_movk_i32 s2, 0x7f                                        // 00000000A980: B002007F
	v_cmp_lt_u32_e32 vcc, s2, v0                               // 00000000A984: 7D920002
	s_and_saveexec_b64 s[2:3], vcc                             // 00000000A988: BE82206A
	s_xor_b64 s[2:3], exec, s[2:3]                             // 00000000A98C: 8882027E
	s_cbranch_execz 7                                          // 00000000A990: BF880007 <atomic_inc_dec_x2+0xb0>
	s_mov_b32 s7, 0x20000                                      // 00000000A994: BE8700FF 00020000
	s_movk_i32 s6, 0x800                                       // 00000000A99C: B0060800
	s_waitcnt vmcnt(0)                                         // 00000000A9A0: BF8C0F70
	buffer_atomic_inc_x2 v[2:3], v6, s[4:7], 0 offen sc0       // 00000000A9A4: E1AC5000 80010206
	s_waitcnt vmcnt(0)                                         // 00000000A9AC: BF8C0F70
	s_andn2_saveexec_b64 s[2:3], s[2:3]                        // 00000000A9B0: BE822302
	s_cbranch_execz 5                                          // 00000000A9B4: BF880005 <atomic_inc_dec_x2+0xcc>
	s_waitcnt vmcnt(0)                                         // 00000000A9B8: BF8C0F70
	flat_atomic_dec_x2 v[2:3], v[4:5], v[2:3] sc0              // 00000000A9BC: DDB10000 02000204
	s_waitcnt vmcnt(0)                                         // 00000000A9C4: BF8C0F70
	s_waitcnt lgkmcnt(0)                                       // 00000000A9C8: BF8CC07F
	s_or_b64 exec, exec, s[2:3]                                // 00000000A9CC: 87FE027E
	s_andn2_saveexec_b64 s[0:1], s[0:1]                        // 00000000A9D0: BE802300
	s_cbranch_execz 65509                                      // 00000000A9D4: BF88FFE5 <atomic_inc_dec_x2+0x6c>
	s_waitcnt vmcnt(0)                                         // 00000000A9D8: BF8C0F70
	global_atomic_inc_x2 v[2:3], v[4:5], v[2:3], off sc0       // 00000000A9DC: DDAD8000 027F0204
	s_waitcnt vmcnt(0)                                         // 00000000A9E4: BF8C0F70
	s_or_b64 exec, exec, s[0:1]                                // 00000000A9E8: 87FE007E
	global_store_dwordx2 v[4:5], v[2:3], off offset:2048       // 00000000A9EC: DC748800 007F0204
	s_endpgm                                                   // 00000000A9F4: BF810000
	s_nop 0                                                    // 00000000A9F8: BF800000
	s_nop 0                                                    // 00000000A9FC: BF800000

000000000000aa00 <atomic_inc_x2_contention>:
	s_load_dwordx2 s[4:5], s[0:1], 0x10                        // 00000000AA00: C0060100 00000010
	s_load_dword s3, s[0:1], 0x2c                              // 00000000AA08: C00200C0 0000002C
	s_load_dwordx2 s[6:7], s[0:1], 0x0                         // 00000000AA10: C0060180 00000000
	s_waitcnt lgkmcnt(0)                                       // 00000000AA18: BF8CC07F
	s_and_b32 s3, s3, 0xffff                                   // 00000000AA1C: 8603FF03 0000FFFF
	s_load_dwordx2 s[0:1], s[4:5], 0x0                         // 00000000AA24: C0060002 00000000
	s_mul_i32 s2, s2, s3                                       // 00000000AA2C: 92020302
	v_add_u32_e32 v0, s2, v0                                   // 00000000AA30: 68000002
	v_ashrrev_i32_e32 v1, 31, v0                               // 00000000AA34: 2202009F
	v_mov_b64_e32 v[2:3], s[6:7]                               // 00000000AA38: 7E047006
	v_lshl_add_u64 v[0:1], v[0:1], 2, s[6:7]                   // 00000000AA3C: D2080000 00190500
	s_waitcnt lgkmcnt(0)                                       // 00000000AA44: BF8CC07F
	v_mov_b64_e32 v[4:5], s[0:1]                               // 00000000AA48: 7E087000
	global_atomic_inc_x2 v[2:3], v[2:3], v[4:5], off sc0       // 00000000AA4C: DDAD8000 027F0402
	s_waitcnt vmcnt(0)                                         // 00000000AA54: BF8C0F70
	global_store_dword v[0:1], v2, off offset:8                // 00000000AA58: DC708008 007F0200
	s_endpgm                                                   // 00000000AA60: BF810000
	s_nop 0                                                    // 00000000AA64: BF800000
	s_nop 0                                                    // 00000000AA68: BF800000
	s_nop 0                                                    // 00000000AA6C: BF800000
	s_nop 0                                                    // 00000000AA70: BF800000
	s_nop 0                                                    // 00000000AA74: BF800000
	s_nop 0                                                    // 00000000AA78: BF800000
	s_nop 0                                                    // 00000000AA7C: BF800000
	s_nop 0                                                    // 00000000AA80: BF800000
	s_nop 0                                                    // 00000000AA84: BF800000
	s_nop 0                                                    // 00000000AA88: BF800000
	s_nop 0                                                    // 00000000AA8C: BF800000
	s_nop 0                                                    // 00000000AA90: BF800000
	s_nop 0                                                    // 00000000AA94: BF800000
	s_nop 0                                                    // 00000000AA98: BF800000
	s_nop 0                                                    // 00000000AA9C: BF800000
	s_nop 0                                                    // 00000000AAA0: BF800000
	s_nop 0                                                    // 00000000AAA4: BF800000
	s_nop 0                                                    // 00000000AAA8: BF800000
	s_nop 0                                                    // 00000000AAAC: BF800000
	s_nop 0                                                    // 00000000AAB0: BF800000
	s_nop 0                                                    // 00000000AAB4: BF800000
	s_nop 0                                                    // 00000000AAB8: BF800000
	s_nop 0                                                    // 00000000AABC: BF800000
	s_nop 0                                                    // 00000000AAC0: BF800000
	s_nop 0                                                    // 00000000AAC4: BF800000
	s_nop 0                                                    // 00000000AAC8: BF800000
	s_nop 0                                                    // 00000000AACC: BF800000
	s_nop 0                                                    // 00000000AAD0: BF800000
	s_nop 0                                                    // 00000000AAD4: BF800000
	s_nop 0                                                    // 00000000AAD8: BF800000
	s_nop 0                                                    // 00000000AADC: BF800000
	s_nop 0                                                    // 00000000AAE0: BF800000
	s_nop 0                                                    // 00000000AAE4: BF800000
	s_nop 0                                                    // 00000000AAE8: BF800000
	s_nop 0                                                    // 00000000AAEC: BF800000
	s_nop 0                                                    // 00000000AAF0: BF800000
	s_nop 0                                                    // 00000000AAF4: BF800000
	s_nop 0                                                    // 00000000AAF8: BF800000
	s_nop 0                                                    // 00000000AAFC: BF800000

000000000000ab00 <format_load>:
	s_load_dwordx2 s[8:9], s[0:1], 0x10                        // 00000000AB00: C0060200 00000010
	s_load_dwordx4 s[4:7], s[0:1], 0x0                         // 00000000AB08: C00A0100 00000000
	s_waitcnt lgkmcnt(0)                                       // 00000000AB10: BF8CC07F
	s_load_dwordx2 s[10:11], s[8:9], 0x0                       // 00000000AB14: C0060284 00000000
	s_load_dword s2, s[8:9], 0x8                               // 00000000AB1C: C0020084 00000008
	s_mov_b32 s0, s6                                           // 00000000AB24: BE800006
	s_waitcnt lgkmcnt(0)                                       // 00000000AB28: BF8CC07F
	s_lshl_b32 s1, s11, 16                                     // 00000000AB2C: 8E01900B
	s_or_b32 s1, s1, s7                                        // 00000000AB30: 87010701
	s_mov_b32 s3, s10                                          // 00000000AB34: BE83000A
	buffer_load_format_xyzw v[2:5], v0, s[0:3], 0 idxen        // 00000000AB38: E00C2000 80000200
	s_waitcnt vmcnt(0)                                         // 00000000AB40: BF8C0F70
	v_lshlrev_b32_e32 v0, 4, v0                                // 00000000AB44: 24000084
	global_store_dwordx4 v0, v[2:5], s[4:5]                    // 00000000AB48: DC7C8000 00040200
	s_endpgm                                                   // 00000000AB50: BF810000
	s_nop 0                                                    // 00000000AB54: BF800000
	s_nop 0                                                    // 00000000AB58: BF800000
	s_nop 0                                                    // 00000000AB5C: BF800000
	s_nop 0                                                    // 00000000AB60: BF800000
	s_nop 0                                                    // 00000000AB64: BF800000
	s_nop 0                                                    // 00000000AB68: BF800000
	s_nop 0                                                    // 00000000AB6C: BF800000
	s_nop 0                                                    // 00000000AB70: BF800000
	s_nop 0                                                    // 00000000AB74: BF800000
	s_nop 0                                                    // 00000000AB78: BF800000
	s_nop 0                                                    // 00000000AB7C: BF800000
	s_nop 0                                                    // 00000000AB80: BF800000
	s_nop 0                                                    // 00000000AB84: BF800000
	s_nop 0                                                    // 00000000AB88: BF800000
	s_nop 0                                                    // 00000000AB8C: BF800000
	s_nop 0                                                    // 00000000AB90: BF800000
	s_nop 0                                                    // 00000000AB94: BF800000
	s_nop 0                                                    // 00000000AB98: BF800000
	s_nop 0                                                    // 00000000AB9C: BF800000
	s_nop 0                                                    // 00000000ABA0: BF800000
	s_nop 0                                                    // 00000000ABA4: BF800000
	s_nop 0                                                    // 00000000ABA8: BF800000
	s_nop 0                                                    // 00000000ABAC: BF800000
	s_nop 0                                                    // 00000000ABB0: BF800000
	s_nop 0                                                    // 00000000ABB4: BF800000
	s_nop 0                                                    // 00000000ABB8: BF800000
	s_nop 0                                                    // 00000000ABBC: BF800000
	s_nop 0                                                    // 00000000ABC0: BF800000
	s_nop 0                                                    // 00000000ABC4: BF800000
	s_nop 0                                                    // 00000000ABC8: BF800000
	s_nop 0                                                    // 00000000ABCC: BF800000
	s_nop 0                                                    // 00000000ABD0: BF800000
	s_nop 0                                                    // 00000000ABD4: BF800000
	s_nop 0                                                    // 00000000ABD8: BF800000
	s_nop 0                                                    // 00000000ABDC: BF800000
	s_nop 0                                                    // 00000000ABE0: BF800000
	s_nop 0                                                    // 00000000ABE4: BF800000
	s_nop 0                                                    // 00000000ABE8: BF800000
	s_nop 0                                                    // 00000000ABEC: BF800000
	s_nop 0                                                    // 00000000ABF0: BF800000
	s_nop 0                                                    // 00000000ABF4: BF800000
	s_nop 0                                                    // 00000000ABF8: BF800000
	s_nop 0                                                    // 00000000ABFC: BF800000

000000000000ac00 <format_load_d16>:
	s_load_dwordx2 s[2:3], s[0:1], 0x10                        // 00000000AC00: C0060080 00000010
	s_load_dwordx4 s[4:7], s[0:1], 0x0                         // 00000000AC08: C00A0100 00000000
	v_mov_b32_e32 v4, 0x11111111                               // 00000000AC10: 7E0802FF 11111111
	v_mov_b32_e32 v5, 0xaaaa1111                               // 00000000AC18: 7E0A02FF AAAA1111
	v_mov_b32_e32 v6, 0x22225555                               // 00000000AC20: 7E0C02FF 22225555
	s_waitcnt lgkmcnt(0)                                       // 00000000AC28: BF8CC07F
	s_load_dwordx2 s[8:9], s[2:3], 0x0                         // 00000000AC2C: C0060201 00000000
	v_mov_b32_e32 v7, 0x77772222                               // 00000000AC34: 7E0E02FF 77772222
	s_load_dword s2, s[2:3], 0x8                               // 00000000AC3C: C0020081 00000008
	s_mov_b32 s0, s6                                           // 00000000AC44: BE800006
	s_waitcnt lgkmcnt(0)                                       // 00000000AC48: BF8CC07F
	s_lshl_b32 s1, s9, 16                                      // 00000000AC4C: 8E019009
	s_mov_b32 s3, s8                                           // 00000000AC50: BE830008
	s_or_b32 s1, s1, s7                                        // 00000000AC54: 87010701
	buffer_load_format_d16_xyzw v[2:3], v0, s[0:3], 0 idxen    // 00000000AC58: E02C2000 80000200
	buffer_load_format_d16_xyz v[4:5], v0, s[0:3], 0 idxen     // 00000000AC60: E0282000 80000400
	buffer_load_format_d16_hi_x v6, v0, s[0:3], 0 idxen        // 00000000AC68: E0982000 80000600
	buffer_load_format_d16_x v7, v0, s[0:3], 0 idxen           // 00000000AC70: E0202000 80000700
	s_waitcnt vmcnt(0)                                         // 00000000AC78: BF8C0F70
	v_lshlrev_b32_e32 v0, 5, v0                                // 00000000AC7C: 24000085
	global_store_dwordx4 v0, v[2:5], s[4:5]                    // 00000000AC80: DC7C8000 00040200
	global_store_dwordx2 v0, v[6:7], s[4:5] offset:16          // 00000000AC88: DC748010 00040600
	s_endpgm                                                   // 00000000AC90: BF810000
	s_nop 0                                                    // 00000000AC94: BF800000
	s_nop 0                                                    // 00000000AC98: BF800000
	s_nop 0                                                    // 00000000AC9C: BF800000
	s_nop 0                                                    // 00000000ACA0: BF800000
	s_nop 0                                                    // 00000000ACA4: BF800000
	s_nop 0                                                    // 00000000ACA8: BF800000
	s_nop 0                                                    // 00000000ACAC: BF800000
	s_nop 0                                                    // 00000000ACB0: BF800000
	s_nop 0                                                    // 00000000ACB4: BF800000
	s_nop 0                                                    // 00000000ACB8: BF800000
	s_nop 0                                                    // 00000000ACBC: BF800000
	s_nop 0                                                    // 00000000ACC0: BF800000
	s_nop 0                                                    // 00000000ACC4: BF800000
	s_nop 0                                                    // 00000000ACC8: BF800000
	s_nop 0                                                    // 00000000ACCC: BF800000
	s_nop 0                                                    // 00000000ACD0: BF800000
	s_nop 0                                                    // 00000000ACD4: BF800000
	s_nop 0                                                    // 00000000ACD8: BF800000
	s_nop 0                                                    // 00000000ACDC: BF800000
	s_nop 0                                                    // 00000000ACE0: BF800000
	s_nop 0                                                    // 00000000ACE4: BF800000
	s_nop 0                                                    // 00000000ACE8: BF800000
	s_nop 0                                                    // 00000000ACEC: BF800000
	s_nop 0                                                    // 00000000ACF0: BF800000
	s_nop 0                                                    // 00000000ACF4: BF800000
	s_nop 0                                                    // 00000000ACF8: BF800000
	s_nop 0                                                    // 00000000ACFC: BF800000

000000000000ad00 <format_store>:
	s_load_dwordx4 s[4:7], s[0:1], 0x0                         // 00000000AD00: C00A0100 00000000
	s_load_dwordx2 s[8:9], s[0:1], 0x10                        // 00000000AD08: C0060200 00000010
	v_lshlrev_b32_e32 v4, 4, v0                                // 00000000AD10: 24080084
	v_cmp_lt_u32_e32 vcc, 31, v0                               // 00000000AD14: 7D92009F
	s_waitcnt lgkmcnt(0)                                       // 00000000AD18: BF8CC07F
	global_load_dword v2, v4, s[6:7]                           // 00000000AD1C: DC508000 02060004
	s_load_dwordx2 s[10:11], s[8:9], 0x0                       // 00000000AD24: C0060284 00000000
	s_load_dword s2, s[8:9], 0x8                               // 00000000AD2C: C0020084 00000008
	s_waitcnt lgkmcnt(0)                                       // 00000000AD34: BF8CC07F
	s_lshl_b32 s0, s11, 16                                     // 00000000AD38: 8E00900B
	s_or_b32 s1, s0, s5                                        // 00000000AD3C: 87010500
	s_mov_b32 s0, s4                                           // 00000000AD40: BE800004
	s_mov_b32 s3, s10                                          // 00000000AD44: BE83000A
	s_and_saveexec_b64 s[4:5], vcc                             // 00000000AD48: BE84206A
	s_xor_b64 s[4:5], exec, s[4:5]                             // 00000000AD4C: 8884047E
	s_cbranch_execnz 3                                         // 00000000AD50: BF890003 <format_store+0x60>
	s_andn2_saveexec_b64 s[4:5], s[4:5]                        // 00000000AD54: BE842304
	s_cbranch_execnz 7                                         // 00000000AD58: BF890007 <format_store+0x78>
	s_endpgm                                                   // 00000000AD5C: BF810000
	s_waitcnt vmcnt(0)                                         // 00000000AD60: BF8C0F70
	buffer_store_format_d16_xy v2, v0, s[0:3], 0 idxen         // 00000000AD64: E0342000 80000200
	s_waitcnt vmcnt(0)                                         // 00000000AD6C: BF8C0F70
	s_andn2_saveexec_b64 s[4:5], s[4:5]                        // 00000000AD70: BE842304
	s_cbranch_execz 65529                                      // 00000000AD74: BF88FFF9 <format_store+0x5c>
	v_mov_b32_e32 v5, 0                                        // 00000000AD78: 7E0A0280
	v_lshl_add_u64 v[4:5], s[6:7], 0, v[4:5]                   // 00000000AD7C: D2080004 04110006
	global_load_dwordx3 v[4:6], v[4:5], off offset:4           // 00000000AD84: DC588004 047F0004
	s_waitcnt vmcnt(0)                                         // 00000000AD8C: BF8C0F70
	v_mov_b32_e32 v3, v4                                       // 00000000AD90: 7E060304
	v_mov_b32_e32 v4, v5                                       // 00000000AD94: 7E080305
	v_mov_b32_e32 v5, v6                                       // 00000000AD98: 7E0A0306
	buffer_store_format_xyzw v[2:5], v0, s[0:3], 0 idxen       // 00000000AD9C: E01C2000 80000200
	s_waitcnt vmcnt(0)                                         // 00000000ADA4: BF8C0F70
	s_endpgm                                                   // 00000000ADA8: BF810000
	s_nop 0                                                    // 00000000ADAC: BF800000
	s_nop 0                                                    // 00000000ADB0: BF800000
	s_nop 0                                                    // 00000000ADB4: BF800000
	s_nop 0                                                    // 00000000ADB8: BF800000
	s_nop 0                                                    // 00000000ADBC: BF800000
	s_nop 0                                                    // 00000000ADC0: BF800000
	s_nop 0                                                    // 00000000ADC4: BF800000
	s_nop 0                                                    // 00000000ADC8: BF800000
	s_nop 0                                                    // 00000000ADCC: BF800000
	s_nop 0                                                    // 00000000ADD0: BF800000
	s_nop 0                                                    // 00000000ADD4: BF800000
	s_nop 0                                                    // 00000000ADD8: BF800000
	s_nop 0                                                    // 00000000ADDC: BF800000
	s_nop 0                                                    // 00000000ADE0: BF800000
	s_nop 0                                                    // 00000000ADE4: BF800000
	s_nop 0                                                    // 00000000ADE8: BF800000
	s_nop 0                                                    // 00000000ADEC: BF800000
	s_nop 0                                                    // 00000000ADF0: BF800000
	s_nop 0                                                    // 00000000ADF4: BF800000
	s_nop 0                                                    // 00000000ADF8: BF800000
	s_nop 0                                                    // 00000000ADFC: BF800000

000000000000ae00 <tbuffer>:
	s_load_dwordx2 s[8:9], s[0:1], 0x10                        // 00000000AE00: C0060200 00000010
	v_lshlrev_b32_e32 v1, 4, v0                                // 00000000AE08: 24020084
	s_mov_b32 s3, 0x20000                                      // 00000000AE0C: BE8300FF 00020000
	s_mov_b32 s10, 64                                          // 00000000AE14: BE8A00C0
	s_mov_b32 s11, s3                                          // 00000000AE18: BE8B0003
	s_waitcnt lgkmcnt(0)                                       // 00000000AE1C: BF8CC07F
	global_load_dwordx3 v[6:8], v1, s[8:9] offset:16           // 00000000AE20: DC588010 06080001
	s_load_dwordx4 s[4:7], s[0:1], 0x0                         // 00000000AE28: C00A0100 00000000
	s_load_dword s2, s[8:9], 0x8                               // 00000000AE30: C0020084 00000008
	v_mov_b32_e32 v9, 0x12345678                               // 00000000AE38: 7E1202FF 12345678
	s_waitcnt lgkmcnt(0)                                       // 00000000AE40: BF8CC07F
	s_or_b32 s1, s7, 0x80000                                   // 00000000AE44: 8701FF07 00080000
	s_add_u32 s8, s6, 0x800                                    // 00000000AE4C: 8008FF06 00000800
	s_mov_b32 s0, s6                                           // 00000000AE54: BE800006
	s_addc_u32 s6, s7, 0                                       // 00000000AE58: 82068007
	s_or_b32 s9, s6, 0x40000                                   // 00000000AE5C: 8709FF06 00040000
	s_add_u32 s6, s4, 0x1000                                   // 00000000AE64: 8006FF04 00001000
	s_mov_b64 s[14:15], s[10:11]                               // 00000000AE6C: BE8E010A
	s_mov_b64 s[12:13], s[8:9]                                 // 00000000AE70: BE8C0108
	s_addc_u32 s7, s5, 0                                       // 00000000AE74: 82078005
	s_mov_b32 s12, s6                                          // 00000000AE78: BE8C0006
	s_or_b32 s13, s7, 0x40000                                  // 00000000AE7C: 870DFF07 00040000
	s_waitcnt vmcnt(0)                                         // 00000000AE84: BF8C0F70
	tbuffer_load_format_xyzw v[2:5], v0, s[0:3], 0 format:[BUF_DATA_FORMAT_16_16_16_16,BUF_NUM_FORMAT_SNORM] idxen// 00000000AE88: E8E1A000 80000200
	tbuffer_load_format_d16_xy v9, v0, s[8:11], 0 format:[BUF_DATA_FORMAT_10_11_11,BUF_NUM_FORMAT_FLOAT] idxen// 00000000AE90: EBB4A000 80020900
	tbuffer_store_format_xyz v[6:8], v0, s[12:15], 0 format:[BUF_DATA_FORMAT_8_8_8_8] idxen// 00000000AE98: E8532000 80030600
	s_waitcnt vmcnt(0)                                         // 00000000AEA0: BF8C0F70
	v_lshlrev_b32_e32 v0, 2, v0                                // 00000000AEA4: 24000082
	global_store_dwordx4 v1, v[2:5], s[4:5]                    // 00000000AEA8: DC7C8000 00040201
	global_store_dword v0, v9, s[4:5] offset:1024              // 00000000AEB0: DC708400 00040900
	s_endpgm                                                   // 00000000AEB8: BF810000
	s_nop 0                                                    // 00000000AEBC: BF800000
	s_nop 0                                                    // 00000000AEC0: BF800000
	s_nop 0                                                    // 00000000AEC4: BF800000
	s_nop 0                                                    // 00000000AEC8: BF800000
	s_nop 0                                                    // 00000000AECC: BF800000
	s_nop 0                                                    // 00000000AED0: BF800000
	s_nop 0                                                    // 00000000AED4: BF800000
	s_nop 0                                                    // 00000000AED8: BF800000
	s_nop 0                                                    // 00000000AEDC: BF800000
	s_nop 0                                                    // 00000000AEE0: BF800000
	s_nop 0                                                    // 00000000AEE4: BF800000
	s_nop 0                                                    // 00000000AEE8: BF800000
	s_nop 0                                                    // 00000000AEEC: BF800000
	s_nop 0                                                    // 00000000AEF0: BF800000
	s_nop 0                                                    // 00000000AEF4: BF800000
	s_nop 0                                                    // 00000000AEF8: BF800000
	s_nop 0                                                    // 00000000AEFC: BF800000

000000000000af00 <typed_raw>:
	s_load_dwordx2 s[8:9], s[0:1], 0x10                        // 00000000AF00: C0060200 00000010
	v_lshlrev_b32_e32 v13, 4, v0                               // 00000000AF08: 241A0084
	v_mov_b32_e32 v10, 0x12345678                              // 00000000AF0C: 7E1402FF 12345678
	v_lshlrev_b32_e32 v18, 3, v0                               // 00000000AF14: 24240083
	v_lshlrev_b32_e32 v1, 2, v0                                // 00000000AF18: 24020082
	s_waitcnt lgkmcnt(0)                                       // 00000000AF1C: BF8CC07F
	global_load_dwordx4 v[14:17], v13, s[8:9] offset:64        // 00000000AF20: DC5C8040 0E08000D
	s_load_dwordx4 s[4:7], s[0:1], 0x0                         // 00000000AF28: C00A0100 00000000
	s_load_dwordx2 s[10:11], s[8:9], 0x8                       // 00000000AF30: C0060284 00000008
	s_load_dword s15, s[8:9], 0x0                              // 00000000AF38: C00203C4 00000000
	s_load_dword s2, s[8:9], 0x10                              // 00000000AF40: C0020084 00000010
	v_mov_b32_e32 v12, 0                                       // 00000000AF48: 7E180280
	s_waitcnt lgkmcnt(0)                                       // 00000000AF4C: BF8CC07F
	s_add_u32 s0, s4, 0x1000                                   // 00000000AF50: 8000FF04 00001000
	s_mov_b32 s12, s6                                          // 00000000AF58: BE8C0006
	s_mov_b32 s13, s7                                          // 00000000AF5C: BE8D0007
	s_mov_b32 s14, s10                                         // 00000000AF60: BE8E000A
	s_addc_u32 s1, s5, 0                                       // 00000000AF64: 82018005
	s_mov_b32 s3, s15                                          // 00000000AF68: BE83000F
	s_waitcnt vmcnt(0)                                         // 00000000AF6C: BF8C0F70
	buffer_load_format_xyzw v[6:9], v13, s[12:15], 0 offen     // 00000000AF70: E00C1000 8003060D
	buffer_load_format_x v11, off, s[12:15], s11               // 00000000AF78: E0000000 0B030B00
	tbuffer_load_format_xyzw v[2:5], v18, s[12:15], 0 format:[BUF_DATA_FORMAT_16_16_16_16,BUF_NUM_FORMAT_SNORM] offen// 00000000AF80: E8E19000 80030212
	tbuffer_load_format_d16_xy v10, off, s[12:15], s11 format:[BUF_DATA_FORMAT_10_11_11,BUF_NUM_FORMAT_FLOAT] offset:4// 00000000AF88: EBB48004 0B030A00
	buffer_store_format_xyzw v[14:17], v13, s[0:3], 0 offen    // 00000000AF90: E01C1000 80000E0D
	s_waitcnt vmcnt(0)                                         // 00000000AF98: BF8C0F70
	v_cmp_eq_u32_e32 vcc, 0, v0                                // 00000000AF9C: 7D940080
	s_and_saveexec_b64 s[6:7], vcc                             // 00000000AFA0: BE86206A
	s_cbranch_execz 7                                          // 00000000AFA4: BF880007 <typed_raw+0xc4>
	global_load_dwordx2 v[12:13], v12, s[8:9] offset:64        // 00000000AFA8: DC548040 0C08000C
	s_movk_i32 s8, 0x2bc                                       // 00000000AFB0: B00802BC
	s_waitcnt vmcnt(0)                                         // 00000000AFB4: BF8C0F70
	tbuffer_store_format_xy v[12:13], off, s[0:3], s8 format:[BUF_DATA_FORMAT_16_16] offset:4// 00000000AFB8: E82A8004 08000C00
	s_waitcnt vmcnt(0)                                         // 00000000AFC0: BF8C0F70
	s_or_b64 exec, exec, s[6:7]                                // 00000000AFC4: 87FE067E
	v_lshlrev_b32_e32 v0, 2, v1                                // 00000000AFC8: 24000282
	global_store_dwordx4 v0, v[6:9], s[4:5]                    // 00000000AFCC: DC7C8000 00040600
	global_store_dword v1, v11, s[4:5] offset:1024             // 00000000AFD4: DC708400 00040B01
	global_store_dwordx4 v0, v[2:5], s[4:5] offset:1280        // 00000000AFDC: DC7C8500 00040200
	global_store_dword v1, v10, s[4:5] offset:2304             // 00000000AFE4: DC708900 00040A01
	s_endpgm                                                   // 00000000AFEC: BF810000
	s_nop 0                                                    // 00000000AFF0: BF800000
	s_nop 0                                                    // 00000000AFF4: BF800000
	s_nop 0                                                    // 00000000AFF8: BF800000
	s_nop 0                                                    // 00000000AFFC: BF800000

000000000000b000 <swizzled_load>:
	s_load_dwordx2 s[2:3], s[0:1], 0x10                        // 00000000B000: C0060080 00000010
	s_load_dwordx4 s[4:7], s[0:1], 0x0                         // 00000000B008: C00A0100 00000000
	v_mov_b32_e32 v1, 3                                        // 00000000B010: 7E020283
	v_mul_u32_u24_e32 v2, 0x5556, v0                           // 00000000B014: 100400FF 00005556
	v_mul_lo_u16_sdwa v1, v2, v1 dst_sel:DWORD dst_unused:UNUSED_PAD src0_sel:WORD_1 src1_sel:DWORD// 00000000B01C: 520202F9 06050602
	s_waitcnt lgkmcnt(0)                                       // 00000000B024: BF8CC07F
	s_load_dwordx2 s[8:9], s[2:3], 0x0                         // 00000000B028: C0060201 00000000
	s_mov_b32 s0, s6                                           // 00000000B030: BE800006
	v_sub_u16_e32 v1, v0, v1                                   // 00000000B034: 4E020300
	s_load_dword s2, s[2:3], 0x8                               // 00000000B038: C0020081 00000008
	v_lshlrev_b16_e32 v1, 2, v1                                // 00000000B040: 54020282
	s_waitcnt lgkmcnt(0)                                       // 00000000B044: BF8CC07F
	s_lshl_b32 s1, s8, 21                                      // 00000000B048: 8E019508
	s_lshl_b32 s6, s9, 16                                      // 00000000B04C: 8E069009
	s_or_b32 s3, s1, 0x20000                                   // 00000000B050: 8703FF01 00020000
	s_or_b32 s1, s6, s7                                        // 00000000B058: 87010706
	s_bitset1_b32 s1, 31                                       // 00000000B05C: BE811A9F
	buffer_load_dword v1, v[0:1], s[0:3], 0 idxen offen        // 00000000B060: E0503000 80000100
	s_waitcnt vmcnt(0)                                         // 00000000B068: BF8C0F70
	v_lshlrev_b32_e32 v0, 2, v0                                // 00000000B06C: 24000082
	global_store_dword v0, v1, s[4:5]                          // 00000000B070: DC708000 00040100
	s_endpgm                                                   // 00000000B078: BF810000
	s_nop 0                                                    // 00000000B07C: BF800000
	s_nop 0                                                    // 00000000B080: BF800000
	s_nop 0                                                    // 00000000B084: BF800000
	s_nop 0                                                    // 00000000B088: BF800000
	s_nop 0                                                    // 00000000B08C: BF800000
	s_nop 0                                                    // 00000000B090: BF800000
	s_nop 0                                                    // 00000000B094: BF800000
	s_nop 0                                                    // 00000000B098: BF800000
	s_nop 0                                                    // 00000000B09C: BF800000
	s_nop 0                                                    // 00000000B0A0: BF800000
	s_nop 0                                                    // 00000000B0A4: BF800000
	s_nop 0                                                    // 00000000B0A8: BF800000
	s_nop 0                                                    // 00000000B0AC: BF800000
	s_nop 0                                                    // 00000000B0B0: BF800000
	s_nop 0                                                    // 00000000B0B4: BF800000
	s_nop 0                                                    // 00000000B0B8: BF800000
	s_nop 0                                                    // 00000000B0BC: BF800000
	s_nop 0                                                    // 00000000B0C0: BF800000
	s_nop 0                                                    // 00000000B0C4: BF800000
	s_nop 0                                                    // 00000000B0C8: BF800000
	s_nop 0                                                    // 00000000B0CC: BF800000
	s_nop 0                                                    // 00000000B0D0: BF800000
	s_nop 0                                                    // 00000000B0D4: BF800000
	s_nop 0                                                    // 00000000B0D8: BF800000
	s_nop 0                                                    // 00000000B0DC: BF800000
	s_nop 0                                                    // 00000000B0E0: BF800000
	s_nop 0                                                    // 00000000B0E4: BF800000
	s_nop 0                                                    // 00000000B0E8: BF800000
	s_nop 0                                                    // 00000000B0EC: BF800000
	s_nop 0                                                    // 00000000B0F0: BF800000
	s_nop 0                                                    // 00000000B0F4: BF800000
	s_nop 0                                                    // 00000000B0F8: BF800000
	s_nop 0                                                    // 00000000B0FC: BF800000

000000000000b100 <buffer_load_lds>:
	s_movk_i32 s2, 0x180                                       // 00000000B100: B0020180
	v_cmp_gt_u32_e32 vcc, s2, v0                               // 00000000B104: 7D980002
	v_lshlrev_b32_e32 v2, 2, v0                                // 00000000B108: 24040082
	s_and_saveexec_b64 s[6:7], vcc                             // 00000000B10C: BE86206A
	s_cbranch_execz 40                                         // 00000000B110: BF880028 <buffer_load_lds+0xb4>
	s_movk_i32 s2, 0x140                                       // 00000000B114: B0020140
	v_sub_u32_e64 v1, s2, v0 clamp                             // 00000000B118: D1358001 00020002
	v_add_u32_e32 v1, 63, v1                                   // 00000000B120: 680202BF
	v_lshrrev_b32_e32 v4, 6, v1                                // 00000000B124: 20080286
	v_add_u32_e32 v1, 2, v4                                    // 00000000B128: 68020882
	s_mov_b32 s8, 0                                            // 00000000B12C: BE880080
	v_and_b32_e32 v3, 30, v1                                   // 00000000B130: 2606029E
	v_mov_b32_e32 v1, v4                                       // 00000000B134: 7E020304
	v_lshlrev_b32_e32 v5, 2, v0                                // 00000000B138: 240A0082
	s_mov_b32 s9, 1                                            // 00000000B13C: BE890081
	s_mov_b64 s[10:11], 0                                      // 00000000B140: BE8A0180
	v_mov_b32_e32 v6, 0x5a5a5a5a                               // 00000000B144: 7E0C02FF 5A5A5A5A
	s_mov_b32 s12, s8                                          // 00000000B14C: BE8C0008
	s_branch 9                                                 // 00000000B150: BF820009 <buffer_load_lds+0x78>
	s_or_b64 exec, exec, s[4:5]                                // 00000000B154: 87FE047E
	s_add_i32 s12, s12, 2                                      // 00000000B158: 810C820C
	v_cmp_eq_u32_e64 s[2:3], s12, v3                           // 00000000B15C: D0CA0002 0002060C
	s_or_b64 s[10:11], s[2:3], s[10:11]                        // 00000000B164: 878A0A02
	v_add_u32_e32 v5, 0x200, v5                                // 00000000B168: 680A0AFF 00000200
	s_andn2_b64 exec, exec, s[10:11]                           // 00000000B170: 89FE0A7E
	s_cbranch_execz 15                                         // 00000000B174: BF88000F <buffer_load_lds+0xb4>
	s_mov_b32 s13, s12                                         // 00000000B178: BE8D000C
	s_or_b64 s[4:5], s[12:13], s[8:9]                          // 00000000B17C: 8784080C
	v_cmp_le_u32_e64 s[2:3], s5, v1                            // 00000000B180: D0CB0002 00020205
	v_cmp_le_u32_e64 s[4:5], s4, v4                            // 00000000B188: D0CB0004 00020804
	s_and_saveexec_b64 s[14:15], s[4:5]                        // 00000000B190: BE8E2004
	ds_write_b32 v5, v6                                        // 00000000B194: D81A0000 00000605
	s_or_b64 exec, exec, s[14:15]                              // 00000000B19C: 87FE0E7E
	s_and_saveexec_b64 s[4:5], s[2:3]                          // 00000000B1A0: BE842002
	s_cbranch_execz 65515                                      // 00000000B1A4: BF88FFEB <buffer_load_lds+0x54>
	ds_write_b32 v5, v6 offset:256                             // 00000000B1A8: D81A0100 00000605
	s_branch 65512                                             // 00000000B1B0: BF82FFE8 <buffer_load_lds+0x54>
	s_or_b64 exec, exec, s[6:7]                                // 00000000B1B4: 87FE067E
	s_load_dwordx4 s[0:3], s[0:1], 0x0                         // 00000000B1B8: C00A0000 00000000
	s_mov_b64 s[8:9], src_shared_base                          // 00000000B1C0: BE8801EB
	s_movk_i32 s8, 0x100                                       // 00000000B1C4: B0080100
	s_cmp_lg_u64 s[8:9], 0                                     // 00000000B1C8: BF138008
	s_movk_i32 s8, 0x200                                       // 00000000B1CC: B0080200
	s_cselect_b32 s10, 0x100, -1                               // 00000000B1D0: 850AC1FF 00000100
	s_cmp_lg_u64 s[8:9], 0                                     // 00000000B1D8: BF138008
	s_waitcnt lgkmcnt(0)                                       // 00000000B1DC: BF8CC07F
	s_barrier                                                  // 00000000B1E0: BF8A0000
	s_mov_b32 s7, 0x20000                                      // 00000000B1E4: BE8700FF 00020000
	s_movk_i32 s6, 0x1000                                      // 00000000B1EC: B0061000
	s_mov_b32 s4, s2                                           // 00000000B1F0: BE840002
	s_mov_b32 s5, s3                                           // 00000000B1F4: BE850003
	v_mul_u32_u24_e32 v1, 3, v0                                // 00000000B1F8: 10020083
	v_lshl_or_b32 v3, v0, 1, 1                                 // 00000000B1FC: D2000003 02050300
	v_mul_u32_u24_e32 v4, 12, v0                               // 00000000B204: 1008008C
	s_cselect_b32 s8, 0x200, -1                                // 00000000B208: 8508C1FF 00000200
	s_mov_b32 s9, 0                                            // 00000000B210: BE890080
	s_mov_b32 m0, s9                                           // 00000000B214: BEFC0009
	buffer_load_ubyte v1, s[4:7], 0 offen lds                  // 00000000B218: E0411000 80010001
	s_mov_b32 m0, s10                                          // 00000000B220: BEFC000A
	buffer_load_sshort v3, s[4:7], 0 offen lds                 // 00000000B224: E04D1000 80010003
	s_mov_b32 m0, s8                                           // 00000000B22C: BEFC0008
	buffer_load_dwordx3 v4, s[4:7], 0 offen lds                // 00000000B230: E0591000 80010004
	s_waitcnt vmcnt(0)                                         // 00000000B238: BF8C0F70
	s_mov_b64 s[2:3], 0                                        // 00000000B23C: BE820180
	s_barrier                                                  // 00000000B240: BF8A0000
	s_and_saveexec_b64 s[4:5], vcc                             // 00000000B244: BE84206A
	s_cbranch_execz 21                                         // 00000000B248: BF880015 <buffer_load_lds+0x1a0>
	v_mov_b32_e32 v3, 0                                        // 00000000B24C: 7E060280
	v_subrev_u32_e32 v4, 64, v0                                // 00000000B250: 6C0800C0
	v_lshl_add_u64 v[0:1], s[0:1], 0, v[2:3]                   // 00000000B254: D2080000 04090000
	s_mov_b64 s[0:1], 0x100                                    // 00000000B25C: BE8001FF 00000100
	s_movk_i32 s4, 0x13f                                       // 00000000B264: B004013F
	ds_read_b32 v3, v2                                         // 00000000B268: D86C0000 03000002
	v_add_u32_e32 v4, 64, v4                                   // 00000000B270: 680808C0
	v_cmp_lt_u32_e32 vcc, s4, v4                               // 00000000B274: 7D920804
	v_add_u32_e32 v2, 0x100, v2                                // 00000000B278: 680404FF 00000100
	s_or_b64 s[2:3], vcc, s[2:3]                               // 00000000B280: 8782026A
	s_waitcnt lgkmcnt(0)                                       // 00000000B284: BF8CC07F
	global_store_dword v[0:1], v3, off                         // 00000000B288: DC708000 007F0300
	v_lshl_add_u64 v[0:1], v[0:1], 0, s[0:1]                   // 00000000B290: D2080000 00010100
	s_andn2_b64 exec, exec, s[2:3]                             // 00000000B298: 89FE027E
	s_cbranch_execnz 65522                                     // 00000000B29C: BF89FFF2 <buffer_load_lds+0x168>
	s_endpgm                                                   // 00000000B2A0: BF810000
	s_nop 0                                                    // 00000000B2A4: BF800000
	s_nop 0                                                    // 00000000B2A8: BF800000
	s_nop 0                                                    // 00000000B2AC: BF800000
	s_nop 0                                                    // 00000000B2B0: BF800000
	s_nop 0                                                    // 00000000B2B4: BF800000
	s_nop 0                                                    // 00000000B2B8: BF800000
	s_nop 0                                                    // 00000000B2BC: BF800000
	s_nop 0                                                    // 00000000B2C0: BF800000
	s_nop 0                                                    // 00000000B2C4: BF800000
	s_nop 0                                                    // 00000000B2C8: BF800000
	s_nop 0                                                    // 00000000B2CC: BF800000
	s_nop 0                                                    // 00000000B2D0: BF800000
	s_nop 0                                                    // 00000000B2D4: BF800000
	s_nop 0                                                    // 00000000B2D8: BF800000
	s_nop 0                                                    // 00000000B2DC: BF800000
	s_nop 0                                                    // 00000000B2E0: BF800000
	s_nop 0                                                    // 00000000B2E4: BF800000
	s_nop 0                                                    // 00000000B2E8: BF800000
	s_nop 0                                                    // 00000000B2EC: BF800000
	s_nop 0                                                    // 00000000B2F0: BF800000
	s_nop 0                                                    // 00000000B2F4: BF800000
	s_nop 0                                                    // 00000000B2F8: BF800000
	s_nop 0                                                    // 00000000B2FC: BF800000

000000000000b300 <load_lds_forms>:
	s_movk_i32 s2, 0x200                                       // 00000000B300: B0020200
	v_cmp_gt_u32_e32 vcc, s2, v0                               // 00000000B304: 7D980002
	v_lshlrev_b32_e32 v2, 2, v0                                // 00000000B308: 24040082
	s_and_saveexec_b64 s[6:7], vcc                             // 00000000B30C: BE86206A
	s_cbranch_execz 40                                         // 00000000B310: BF880028 <load_lds_forms+0xb4>
	s_movk_i32 s2, 0x1c0                                       // 00000000B314: B00201C0
	v_sub_u32_e64 v1, s2, v0 clamp                             // 00000000B318: D1358001 00020002
	v_add_u32_e32 v1, 63, v1                                   // 00000000B320: 680202BF
	v_lshrrev_b32_e32 v4, 6, v1                                // 00000000B324: 20080286
	v_add_u32_e32 v1, 2, v4                                    // 00000000B328: 68020882
	s_mov_b32 s8, 0                                            // 00000000B32C: BE880080
	v_and_b32_e32 v3, 30, v1                                   // 00000000B330: 2606029E
	v_mov_b32_e32 v1, v4                                       // 00000000B334: 7E020304
	s_mov_b32 s9, 1                                            // 00000000B338: BE890081
	s_mov_b64 s[10:11], 0                                      // 00000000B33C: BE8A0180
	v_mov_b32_e32 v5, 0x5a5a5a5a                               // 00000000B340: 7E0A02FF 5A5A5A5A
	v_mov_b32_e32 v6, v2                                       // 00000000B348: 7E0C0302
	s_mov_b32 s12, s8                                          // 00000000B34C: BE8C0008
	s_branch 9                                                 // 00000000B350: BF820009 <load_lds_forms+0x78>
	s_or_b64 exec, exec, s[4:5]                                // 00000000B354: 87FE047E
	s_add_i32 s12, s12, 2                                      // 00000000B358: 810C820C
	v_cmp_eq_u32_e64 s[2:3], s12, v3                           // 00000000B35C: D0CA0002 0002060C
	s_or_b64 s[10:11], s[2:3], s[10:11]                        // 00000000B364: 878A0A02
	v_add_u32_e32 v6, 0x200, v6                                // 00000000B368: 680C0CFF 00000200
	s_andn2_b64 exec, exec, s[10:11]                           // 00000000B370: 89FE0A7E
	s_cbranch_execz 15                                         // 00000000B374: BF88000F <load_lds_forms+0xb4>
	s_mov_b32 s13, s12                                         // 00000000B378: BE8D000C
	s_or_b64 s[4:5], s[12:13], s[8:9]                          // 00000000B37C: 8784080C
	v_cmp_le_u32_e64 s[2:3], s5, v1                            // 00000000B380: D0CB0002 00020205
	v_cmp_le_u32_e64 s[4:5], s4, v4                            // 00000000B388: D0CB0004 00020804
	s_and_saveexec_b64 s[14:15], s[4:5]                        // 00000000B390: BE8E2004
	ds_write_b32 v6, v5                                        // 00000000B394: D81A0000 00000506
	s_or_b64 exec, exec, s[14:15]                              // 00000000B39C: 87FE0E7E
	s_and_saveexec_b64 s[4:5], s[2:3]                          // 00000000B3A0: BE842002
	s_cbranch_execz 65515                                      // 00000000B3A4: BF88FFEB <load_lds_forms+0x54>
	ds_write_b32 v6, v5 offset:256                             // 00000000B3A8: D81A0100 00000506
	s_branch 65512                                             // 00000000B3B0: BF82FFE8 <load_lds_forms+0x54>
	s_or_b64 exec, exec, s[6:7]                                // 00000000B3B4: 87FE067E
	s_load_dwordx4 s[0:3], s[0:1], 0x0                         // 00000000B3B8: C00A0000 00000000
	v_lshlrev_b32_e32 v1, 6, v0                                // 00000000B3C0: 24020086
	s_mov_b64 s[4:5], src_shared_base                          // 00000000B3C4: BE8401EB
	s_movk_i32 s4, 0x100                                       // 00000000B3C8: B0040100
	s_cmp_lg_u64 s[4:5], 0                                     // 00000000B3CC: BF138004
	s_waitcnt lgkmcnt(0)                                       // 00000000B3D0: BF8CC07F
	global_load_dword v3, v1, s[2:3]                           // 00000000B3D4: DC508000 03020001
	s_movk_i32 s4, 0x200                                       // 00000000B3DC: B0040200
	s_cselect_b32 s8, 0x100, -1                                // 00000000B3E0: 8508C1FF 00000100
	s_cmp_lg_u64 s[4:5], 0                                     // 00000000B3E8: BF138004
	s_movk_i32 s4, 0x300                                       // 00000000B3EC: B0040300
	v_mul_u32_u24_e32 v4, 3, v0                                // 00000000B3F0: 10080083
	v_mov_b32_e32 v5, 0                                        // 00000000B3F4: 7E0A0280
	s_cselect_b32 s9, 0x200, -1                                // 00000000B3F8: 8509C1FF 00000200
	s_cmp_lg_u64 s[4:5], 0                                     // 00000000B400: BF138004
	s_movk_i32 s4, 0x400                                       // 00000000B404: B0040400
	v_lshl_add_u64 v[6:7], s[2:3], 0, v[4:5]                   // 00000000B408: D2080006 04110002
	v_lshlrev_b32_e32 v4, 1, v0                                // 00000000B410: 24080081
	s_cselect_b32 s10, 0x300, -1                               // 00000000B414: 850AC1FF 00000300
	s_cmp_lg_u64 s[4:5], 0                                     // 00000000B41C: BF138004
	s_movk_i32 s4, 0x600                                       // 00000000B420: B0040600
	v_lshl_add_u64 v[12:13], s[2:3], 0, v[4:5]                 // 00000000B424: D208000C 04110002
	v_or_b32_e64 v16, 0, 12                                    // 00000000B42C: D1140010 00011880
	s_mov_b32 s6, 22                                           // 00000000B434: BE860096
	s_mov_b32 s7, 0                                            // 00000000B438: BE870080
	v_lshl_add_u64 v[10:11], v[6:7], 0, 1                      // 00000000B43C: D208000A 02050106
	v_lshl_add_u64 v[14:15], v[12:13], 0, 1                    // 00000000B444: D208000E 0205010C
	s_waitcnt vmcnt(0)                                         // 00000000B44C: BF8C0F70
	scratch_store_dword off, v3, off sc0 sc1                   // 00000000B450: DE714000 007F0300
	s_waitcnt vmcnt(0)                                         // 00000000B458: BF8C0F70
	global_load_dword v3, v1, s[2:3] offset:4                  // 00000000B45C: DC508004 03020001
	s_waitcnt vmcnt(0)                                         // 00000000B464: BF8C0F70
	scratch_store_dword off, v3, off offset:4 sc0 sc1          // 00000000B468: DE714004 007F0300
	s_waitcnt vmcnt(0)                                         // 00000000B470: BF8C0F70
	global_load_dword v3, v1, s[2:3] offset:8                  // 00000000B474: DC508008 03020001
	s_waitcnt vmcnt(0)                                         // 00000000B47C: BF8C0F70
	scratch_store_dword off, v3, off offset:8 sc0 sc1          // 00000000B480: DE714008 007F0300
	s_waitcnt vmcnt(0)                                         // 00000000B488: BF8C0F70
	global_load_dword v3, v1, s[2:3] offset:12                 // 00000000B48C: DC50800C 03020001
	s_waitcnt vmcnt(0)                                         // 00000000B494: BF8C0F70
	scratch_store_dword off, v3, off offset:12 sc0 sc1         // 00000000B498: DE71400C 007F0300
	s_waitcnt vmcnt(0)                                         // 00000000B4A0: BF8C0F70
	global_load_dword v3, v1, s[2:3] offset:16                 // 00000000B4A4: DC508010 03020001
	s_waitcnt vmcnt(0)                                         // 00000000B4AC: BF8C0F70
	scratch_store_dword off, v3, off offset:16 sc0 sc1         // 00000000B4B0: DE714010 007F0300
	s_waitcnt vmcnt(0)                                         // 00000000B4B8: BF8C0F70
	global_load_dword v3, v1, s[2:3] offset:20                 // 00000000B4BC: DC508014 03020001
	s_waitcnt vmcnt(0)                                         // 00000000B4C4: BF8C0F70
	scratch_store_dword off, v3, off offset:20 sc0 sc1         // 00000000B4C8: DE714014 007F0300
	s_waitcnt vmcnt(0)                                         // 00000000B4D0: BF8C0F70
	global_load_dword v3, v1, s[2:3] offset:24                 // 00000000B4D4: DC508018 03020001
	s_waitcnt vmcnt(0)                                         // 00000000B4DC: BF8C0F70
	scratch_store_dword off, v3, off offset:24 sc0 sc1         // 00000000B4E0: DE714018 007F0300
	s_waitcnt vmcnt(0)                                         // 00000000B4E8: BF8C0F70
	global_load_dword v3, v1, s[2:3] offset:28                 // 00000000B4EC: DC50801C 03020001
	s_waitcnt vmcnt(0)                                         // 00000000B4F4: BF8C0F70
	scratch_store_dword off, v3, off offset:28 sc0 sc1         // 00000000B4F8: DE71401C 007F0300
	s_waitcnt vmcnt(0)                                         // 00000000B500: BF8C0F70
	global_load_dword v3, v1, s[2:3] offset:32                 // 00000000B504: DC508020 03020001
	s_waitcnt vmcnt(0)                                         // 00000000B50C: BF8C0F70
	scratch_store_dword off, v3, off offset:32 sc0 sc1         // 00000000B510: DE714020 007F0300
	s_waitcnt vmcnt(0)                                         // 00000000B518: BF8C0F70
	global_load_dword v3, v1, s[2:3] offset:36                 // 00000000B51C: DC508024 03020001
	s_waitcnt vmcnt(0)                                         // 00000000B524: BF8C0F70
	scratch_store_dword off, v3, off offset:36 sc0 sc1         // 00000000B528: DE714024 007F0300
	s_waitcnt vmcnt(0)                                         // 00000000B530: BF8C0F70
	global_load_dword v3, v1, s[2:3] offset:40                 // 00000000B534: DC508028 03020001
	s_waitcnt vmcnt(0)                                         // 00000000B53C: BF8C0F70
	scratch_store_dword off, v3, off offset:40 sc0 sc1         // 00000000B540: DE714028 007F0300
	s_waitcnt vmcnt(0)                                         // 00000000B548: BF8C0F70
	global_load_dword v3, v1, s[2:3] offset:44                 // 00000000B54C: DC50802C 03020001
	s_waitcnt vmcnt(0)                                         // 00000000B554: BF8C0F70
	scratch_store_dword off, v3, off offset:44 sc0 sc1         // 00000000B558: DE71402C 007F0300
	s_waitcnt vmcnt(0)                                         // 00000000B560: BF8C0F70
	global_load_dword v3, v1, s[2:3] offset:48                 // 00000000B564: DC508030 03020001
	s_waitcnt vmcnt(0)                                         // 00000000B56C: BF8C0F70
	scratch_store_dword off, v3, off offset:48 sc0 sc1         // 00000000B570: DE714030 007F0300
	s_waitcnt vmcnt(0)                                         // 00000000B578: BF8C0F70
	global_load_dword v3, v1, s[2:3] offset:52                 // 00000000B57C: DC508034 03020001
	s_waitcnt vmcnt(0)                                         // 00000000B584: BF8C0F70
	scratch_store_dword off, v3, off offset:52 sc0 sc1         // 00000000B588: DE714034 007F0300
	s_waitcnt vmcnt(0)                                         // 00000000B590: BF8C0F70
	global_load_dword v3, v1, s[2:3] offset:56                 // 00000000B594: DC508038 03020001
	s_waitcnt vmcnt(0)                                         // 00000000B59C: BF8C0F70
	scratch_store_dword off, v3, off offset:56 sc0 sc1         // 00000000B5A0: DE714038 007F0300
	s_waitcnt vmcnt(0)                                         // 00000000B5A8: BF8C0F70
	global_load_dword v1, v1, s[2:3] offset:60                 // 00000000B5AC: DC50803C 01020001
	v_mov_b32_e32 v3, v5                                       // 00000000B5B4: 7E060305
	v_lshl_add_u64 v[8:9], s[2:3], 0, v[2:3]                   // 00000000B5B8: D2080008 04090002
	s_cselect_b32 s2, 0x400, -1                                // 00000000B5C0: 8502C1FF 00000400
	s_cmp_lg_u64 s[4:5], 0                                     // 00000000B5C8: BF138004
	s_movk_i32 s4, 0x700                                       // 00000000B5CC: B0040700
	s_cselect_b32 s3, 0x600, -1                                // 00000000B5D0: 8503C1FF 00000600
	s_cmp_lg_u64 s[4:5], 0                                     // 00000000B5D8: BF138004
	s_cselect_b32 s4, 0x700, -1                                // 00000000B5DC: 8504C1FF 00000700
	s_waitcnt vmcnt(0)                                         // 00000000B5E4: BF8C0F70
	scratch_store_dword off, v1, off offset:60 sc0 sc1         // 00000000B5E8: DE71403C 007F0100
	s_waitcnt vmcnt(0)                                         // 00000000B5F0: BF8C0F70
	s_barrier                                                  // 00000000B5F4: BF8A0000
	s_mov_b32 m0, s7                                           // 00000000B5F8: BEFC0007
	global_load_lds_ubyte v[6:7], off                          // 00000000B5FC: DC988000 007F0006
	s_waitcnt vmcnt(0)                                         // 00000000B604: BF8C0F70
	s_mov_b32 m0, s8                                           // 00000000B608: BEFC0008
	global_load_lds_sbyte v[10:11], off                        // 00000000B60C: DC9C8000 007F000A
	s_waitcnt vmcnt(0)                                         // 00000000B614: BF8C0F70
	s_mov_b32 m0, s9                                           // 00000000B618: BEFC0009
	global_load_lds_ushort v[14:15], off                       // 00000000B61C: DCA08000 007F000E
	s_waitcnt vmcnt(0)                                         // 00000000B624: BF8C0F70
	s_mov_b32 m0, s10                                          // 00000000B628: BEFC000A
	global_load_lds_sshort v[12:13], off                       // 00000000B62C: DCA48000 007F000C
	s_waitcnt vmcnt(0)                                         // 00000000B634: BF8C0F70
	s_mov_b32 m0, s2                                           // 00000000B638: BEFC0002
	global_load_lds_dword v[8:9], off offset:4                 // 00000000B63C: DCA88004 007F0008
	s_waitcnt vmcnt(0)                                         // 00000000B644: BF8C0F70
	s_mov_b32 m0, s3                                           // 00000000B648: BEFC0003
	scratch_load_lds_dword v16, off                            // 00000000B64C: DCA86000 007F0010
	s_waitcnt vmcnt(0)                                         // 00000000B654: BF8C0F70
	s_mov_b32 m0, s4                                           // 00000000B658: BEFC0004
	scratch_load_lds_ushort off, s6                            // 00000000B65C: DCA04000 00060000
	s_waitcnt vmcnt(0)                                         // 00000000B664: BF8C0F70
	s_barrier                                                  // 00000000B668: BF8A0000
	s_and_saveexec_b64 s[2:3], vcc                             // 00000000B66C: BE82206A
	s_cbranch_execz 77                                         // 00000000B670: BF88004D <load_lds_forms+0x4a8>
	ds_read_b32 v1, v2                                         // 00000000B674: D86C0000 01000002
	s_movk_i32 s2, 0x1c0                                       // 00000000B67C: B00201C0
	v_cmp_gt_u32_e32 vcc, s2, v0                               // 00000000B680: 7D980002
	s_waitcnt lgkmcnt(0)                                       // 00000000B684: BF8CC07F
	global_store_dword v2, v1, s[0:1]                          // 00000000B688: DC708000 00000102
	s_and_saveexec_b64 s[2:3], vcc                             // 00000000B690: BE82206A
	s_xor_b64 s[2:3], exec, s[2:3]                             // 00000000B694: 8882027E
	s_cbranch_execz 67                                         // 00000000B698: BF880043 <load_lds_forms+0x4a8>
	ds_read_b32 v1, v2 offset:256                              // 00000000B69C: D86C0100 01000002
	v_mov_b32_e32 v3, v5                                       // 00000000B6A4: 7E060305
	s_movk_i32 s2, 0x180                                       // 00000000B6A8: B0020180
	v_lshl_add_u64 v[4:5], s[0:1], 0, v[2:3]                   // 00000000B6AC: D2080004 04090000
	v_cmp_gt_u32_e32 vcc, s2, v0                               // 00000000B6B4: 7D980002
	s_waitcnt lgkmcnt(0)                                       // 00000000B6B8: BF8CC07F
	global_store_dword v[4:5], v1, off offset:256              // 00000000B6BC: DC708100 007F0104
	s_and_saveexec_b64 s[0:1], vcc                             // 00000000B6C4: BE80206A
	s_xor_b64 s[0:1], exec, s[0:1]                             // 00000000B6C8: 8880007E
	s_cbranch_execz 54                                         // 00000000B6CC: BF880036 <load_lds_forms+0x4a8>
	ds_read_b32 v1, v2 offset:512                              // 00000000B6D0: D86C0200 01000002
	s_movk_i32 s0, 0x140                                       // 00000000B6D8: B0000140
	v_cmp_gt_u32_e32 vcc, s0, v0                               // 00000000B6DC: 7D980000
	s_waitcnt lgkmcnt(0)                                       // 00000000B6E0: BF8CC07F
	global_store_dword v[4:5], v1, off offset:512              // 00000000B6E4: DC708200 007F0104
	s_and_saveexec_b64 s[0:1], vcc                             // 00000000B6EC: BE80206A
	s_xor_b64 s[0:1], exec, s[0:1]                             // 00000000B6F0: 8880007E
	s_cbranch_execz 44                                         // 00000000B6F4: BF88002C <load_lds_forms+0x4a8>
	ds_read_b32 v1, v2 offset:768                              // 00000000B6F8: D86C0300 01000002
	s_movk_i32 s0, 0x100                                       // 00000000B700: B0000100
	v_cmp_gt_u32_e32 vcc, s0, v0                               // 00000000B704: 7D980000
	s_waitcnt lgkmcnt(0)                                       // 00000000B708: BF8CC07F
	global_store_dword v[4:5], v1, off offset:768              // 00000000B70C: DC708300 007F0104
	s_and_saveexec_b64 s[0:1], vcc                             // 00000000B714: BE80206A
	s_xor_b64 s[0:1], exec, s[0:1]                             // 00000000B718: 8880007E
	s_cbranch_execz 34                                         // 00000000B71C: BF880022 <load_lds_forms+0x4a8>
	ds_read_b32 v1, v2 offset:1024                             // 00000000B720: D86C0400 01000002
	s_movk_i32 s0, 0xc0                                        // 00000000B728: B00000C0
	v_cmp_gt_u32_e32 vcc, s0, v0                               // 00000000B72C: 7D980000
	s_waitcnt lgkmcnt(0)                                       // 00000000B730: BF8CC07F
	global_store_dword v[4:5], v1, off offset:1024             // 00000000B734: DC708400 007F0104
	s_and_saveexec_b64 s[0:1], vcc                             // 00000000B73C: BE80206A
	s_xor_b64 s[0:1], exec, s[0:1]                             // 00000000B740: 8880007E
	s_cbranch_execz 24                                         // 00000000B744: BF880018 <load_lds_forms+0x4a8>
	ds_read_b32 v1, v2 offset:1280                             // 00000000B748: D86C0500 01000002
	s_movk_i32 s0, 0x80                                        // 00000000B750: B0000080
	v_cmp_gt_u32_e32 vcc, s0, v0                               // 00000000B754: 7D980000
	s_waitcnt lgkmcnt(0)                                       // 00000000B758: BF8CC07F
	global_store_dword v[4:5], v1, off offset:1280             // 00000000B75C: DC708500 007F0104
	s_and_saveexec_b64 s[0:1], vcc                             // 00000000B764: BE80206A
	s_xor_b64 s[0:1], exec, s[0:1]                             // 00000000B768: 8880007E
	s_cbranch_execz 14                                         // 00000000B76C: BF88000E <load_lds_forms+0x4a8>
	ds_read_b32 v1, v2 offset:1536                             // 00000000B770: D86C0600 01000002
	v_cmp_gt_u32_e32 vcc, 64, v0                               // 00000000B778: 7D9800C0
	s_waitcnt lgkmcnt(0)                                       // 00000000B77C: BF8CC07F
	global_store_dword v[4:5], v1, off offset:1536             // 00000000B780: DC708600 007F0104
	s_and_saveexec_b64 s[0:1], vcc                             // 00000000B788: BE80206A
	s_xor_b64 s[0:1], exec, s[0:1]                             // 00000000B78C: 8880007E
	s_cbranch_execz 5                                          // 00000000B790: BF880005 <load_lds_forms+0x4a8>
	ds_read_b32 v0, v2 offset:1792                             // 00000000B794: D86C0700 00000002
	s_waitcnt lgkmcnt(0)                                       // 00000000B79C: BF8CC07F
	global_store_dword v[4:5], v0, off offset:1792             // 00000000B7A0: DC708700 007F0004
	s_endpgm                                                   // 00000000B7A8: BF810000
	s_nop 0                                                    // 00000000B7AC: BF800000
	s_nop 0                                                    // 00000000B7B0: BF800000
	s_nop 0                                                    // 00000000B7B4: BF800000
	s_nop 0                                                    // 00000000B7B8: BF800000
	s_nop 0                                                    // 00000000B7BC: BF800000
	s_nop 0                                                    // 00000000B7C0: BF800000
	s_nop 0                                                    // 00000000B7C4: BF800000
	s_nop 0                                                    // 00000000B7C8: BF800000
	s_nop 0                                                    // 00000000B7CC: BF800000
	s_nop 0                                                    // 00000000B7D0: BF800000
	s_nop 0                                                    // 00000000B7D4: BF800000
	s_nop 0                                                    // 00000000B7D8: BF800000
	s_nop 0                                                    // 00000000B7DC: BF800000
	s_nop 0                                                    // 00000000B7E0: BF800000
	s_nop 0                                                    // 00000000B7E4: BF800000
	s_nop 0                                                    // 00000000B7E8: BF800000
	s_nop 0                                                    // 00000000B7EC: BF800000
	s_nop 0                                                    // 00000000B7F0: BF800000
	s_nop 0                                                    // 00000000B7F4: BF800000
	s_nop 0                                                    // 00000000B7F8: BF800000
	s_nop 0                                                    // 00000000B7FC: BF800000
	s_nop 0                                                    // 00000000B800: BF800000
	s_nop 0                                                    // 00000000B804: BF800000
	s_nop 0                                                    // 00000000B808: BF800000
	s_nop 0                                                    // 00000000B80C: BF800000
	s_nop 0                                                    // 00000000B810: BF800000
	s_nop 0                                                    // 00000000B814: BF800000
	s_nop 0                                                    // 00000000B818: BF800000
	s_nop 0                                                    // 00000000B81C: BF800000
	s_nop 0                                                    // 00000000B820: BF800000
	s_nop 0                                                    // 00000000B824: BF800000
	s_nop 0                                                    // 00000000B828: BF800000
	s_nop 0                                                    // 00000000B82C: BF800000
	s_nop 0                                                    // 00000000B830: BF800000
	s_nop 0                                                    // 00000000B834: BF800000
	s_nop 0                                                    // 00000000B838: BF800000
	s_nop 0                                                    // 00000000B83C: BF800000
	s_nop 0                                                    // 00000000B840: BF800000
	s_nop 0                                                    // 00000000B844: BF800000
	s_nop 0                                                    // 00000000B848: BF800000
	s_nop 0                                                    // 00000000B84C: BF800000
	s_nop 0                                                    // 00000000B850: BF800000
	s_nop 0                                                    // 00000000B854: BF800000
	s_nop 0                                                    // 00000000B858: BF800000
	s_nop 0                                                    // 00000000B85C: BF800000
	s_nop 0                                                    // 00000000B860: BF800000
	s_nop 0                                                    // 00000000B864: BF800000
	s_nop 0                                                    // 00000000B868: BF800000
	s_nop 0                                                    // 00000000B86C: BF800000
	s_nop 0                                                    // 00000000B870: BF800000
	s_nop 0                                                    // 00000000B874: BF800000
	s_nop 0                                                    // 00000000B878: BF800000
	s_nop 0                                                    // 00000000B87C: BF800000
	s_nop 0                                                    // 00000000B880: BF800000
	s_nop 0                                                    // 00000000B884: BF800000
	s_nop 0                                                    // 00000000B888: BF800000
	s_nop 0                                                    // 00000000B88C: BF800000
	s_nop 0                                                    // 00000000B890: BF800000
	s_nop 0                                                    // 00000000B894: BF800000
	s_nop 0                                                    // 00000000B898: BF800000
	s_nop 0                                                    // 00000000B89C: BF800000
	s_nop 0                                                    // 00000000B8A0: BF800000
	s_nop 0                                                    // 00000000B8A4: BF800000
	s_nop 0                                                    // 00000000B8A8: BF800000
	s_nop 0                                                    // 00000000B8AC: BF800000
	s_nop 0                                                    // 00000000B8B0: BF800000
	s_nop 0                                                    // 00000000B8B4: BF800000
	s_nop 0                                                    // 00000000B8B8: BF800000
	s_nop 0                                                    // 00000000B8BC: BF800000
	s_nop 0                                                    // 00000000B8C0: BF800000
	s_nop 0                                                    // 00000000B8C4: BF800000
	s_nop 0                                                    // 00000000B8C8: BF800000
	s_nop 0                                                    // 00000000B8CC: BF800000
	s_nop 0                                                    // 00000000B8D0: BF800000
	s_nop 0                                                    // 00000000B8D4: BF800000
	s_nop 0                                                    // 00000000B8D8: BF800000
	s_nop 0                                                    // 00000000B8DC: BF800000
	s_nop 0                                                    // 00000000B8E0: BF800000
	s_nop 0                                                    // 00000000B8E4: BF800000
	s_nop 0                                                    // 00000000B8E8: BF800000
	s_nop 0                                                    // 00000000B8EC: BF800000
	s_nop 0                                                    // 00000000B8F0: BF800000
	s_nop 0                                                    // 00000000B8F4: BF800000
	s_nop 0                                                    // 00000000B8F8: BF800000
	s_nop 0                                                    // 00000000B8FC: BF800000
	s_nop 0                                                    // 00000000B900: BF800000
	s_nop 0                                                    // 00000000B904: BF800000
	s_nop 0                                                    // 00000000B908: BF800000
	s_nop 0                                                    // 00000000B90C: BF800000
	s_nop 0                                                    // 00000000B910: BF800000
	s_nop 0                                                    // 00000000B914: BF800000
	s_nop 0                                                    // 00000000B918: BF800000
	s_nop 0                                                    // 00000000B91C: BF800000
	s_nop 0                                                    // 00000000B920: BF800000
	s_nop 0                                                    // 00000000B924: BF800000
	s_nop 0                                                    // 00000000B928: BF800000
	s_nop 0                                                    // 00000000B92C: BF800000
	s_nop 0                                                    // 00000000B930: BF800000
	s_nop 0                                                    // 00000000B934: BF800000
	s_nop 0                                                    // 00000000B938: BF800000
	s_nop 0                                                    // 00000000B93C: BF800000
	s_nop 0                                                    // 00000000B940: BF800000
	s_nop 0                                                    // 00000000B944: BF800000
	s_nop 0                                                    // 00000000B948: BF800000
	s_nop 0                                                    // 00000000B94C: BF800000
	s_nop 0                                                    // 00000000B950: BF800000
	s_nop 0                                                    // 00000000B954: BF800000
	s_nop 0                                                    // 00000000B958: BF800000
	s_nop 0                                                    // 00000000B95C: BF800000
	s_nop 0                                                    // 00000000B960: BF800000
	s_nop 0                                                    // 00000000B964: BF800000
	s_nop 0                                                    // 00000000B968: BF800000
	s_nop 0                                                    // 00000000B96C: BF800000
	s_nop 0                                                    // 00000000B970: BF800000
	s_nop 0                                                    // 00000000B974: BF800000
	s_nop 0                                                    // 00000000B978: BF800000
	s_nop 0                                                    // 00000000B97C: BF800000
	s_nop 0                                                    // 00000000B980: BF800000
	s_nop 0                                                    // 00000000B984: BF800000
	s_nop 0                                                    // 00000000B988: BF800000
	s_nop 0                                                    // 00000000B98C: BF800000
	s_nop 0                                                    // 00000000B990: BF800000
	s_nop 0                                                    // 00000000B994: BF800000
	s_nop 0                                                    // 00000000B998: BF800000
	s_nop 0                                                    // 00000000B99C: BF800000
	s_nop 0                                                    // 00000000B9A0: BF800000
	s_nop 0                                                    // 00000000B9A4: BF800000
	s_nop 0                                                    // 00000000B9A8: BF800000
	s_nop 0                                                    // 00000000B9AC: BF800000
	s_nop 0                                                    // 00000000B9B0: BF800000
	s_nop 0                                                    // 00000000B9B4: BF800000
	s_nop 0                                                    // 00000000B9B8: BF800000
	s_nop 0                                                    // 00000000B9BC: BF800000
	s_nop 0                                                    // 00000000B9C0: BF800000
	s_nop 0                                                    // 00000000B9C4: BF800000
	s_nop 0                                                    // 00000000B9C8: BF800000
	s_nop 0                                                    // 00000000B9CC: BF800000
	s_nop 0                                                    // 00000000B9D0: BF800000
	s_nop 0                                                    // 00000000B9D4: BF800000
	s_nop 0                                                    // 00000000B9D8: BF800000
	s_nop 0                                                    // 00000000B9DC: BF800000
	s_nop 0                                                    // 00000000B9E0: BF800000
	s_nop 0                                                    // 00000000B9E4: BF800000
	s_nop 0                                                    // 00000000B9E8: BF800000
	s_nop 0                                                    // 00000000B9EC: BF800000
	s_nop 0                                                    // 00000000B9F0: BF800000
	s_nop 0                                                    // 00000000B9F4: BF800000
	s_nop 0                                                    // 00000000B9F8: BF800000
	s_nop 0                                                    // 00000000B9FC: BF800000
	s_nop 0                                                    // 00000000BA00: BF800000
	s_nop 0                                                    // 00000000BA04: BF800000
	s_nop 0                                                    // 00000000BA08: BF800000
	s_nop 0                                                    // 00000000BA0C: BF800000
	s_nop 0                                                    // 00000000BA10: BF800000
	s_nop 0                                                    // 00000000BA14: BF800000
	s_nop 0                                                    // 00000000BA18: BF800000
	s_nop 0                                                    // 00000000BA1C: BF800000
	s_nop 0                                                    // 00000000BA20: BF800000
	s_nop 0                                                    // 00000000BA24: BF800000
	s_nop 0                                                    // 00000000BA28: BF800000
	s_nop 0                                                    // 00000000BA2C: BF800000
	s_nop 0                                                    // 00000000BA30: BF800000
	s_nop 0                                                    // 00000000BA34: BF800000
	s_nop 0                                                    // 00000000BA38: BF800000
	s_nop 0                                                    // 00000000BA3C: BF800000
	s_nop 0                                                    // 00000000BA40: BF800000
	s_nop 0                                                    // 00000000BA44: BF800000
	s_nop 0                                                    // 00000000BA48: BF800000
	s_nop 0                                                    // 00000000BA4C: BF800000
	s_nop 0                                                    // 00000000BA50: BF800000
	s_nop 0                                                    // 00000000BA54: BF800000
	s_nop 0                                                    // 00000000BA58: BF800000
	s_nop 0                                                    // 00000000BA5C: BF800000
	s_nop 0                                                    // 00000000BA60: BF800000
	s_nop 0                                                    // 00000000BA64: BF800000
	s_nop 0                                                    // 00000000BA68: BF800000
	s_nop 0                                                    // 00000000BA6C: BF800000
	s_nop 0                                                    // 00000000BA70: BF800000
	s_nop 0                                                    // 00000000BA74: BF800000
	s_nop 0                                                    // 00000000BA78: BF800000
	s_nop 0                                                    // 00000000BA7C: BF800000
	s_nop 0                                                    // 00000000BA80: BF800000
	s_nop 0                                                    // 00000000BA84: BF800000
	s_nop 0                                                    // 00000000BA88: BF800000
	s_nop 0                                                    // 00000000BA8C: BF800000
	s_nop 0                                                    // 00000000BA90: BF800000
	s_nop 0                                                    // 00000000BA94: BF800000
	s_nop 0                                                    // 00000000BA98: BF800000
	s_nop 0                                                    // 00000000BA9C: BF800000
	s_nop 0                                                    // 00000000BAA0: BF800000
	s_nop 0                                                    // 00000000BAA4: BF800000
	s_nop 0                                                    // 00000000BAA8: BF800000
	s_nop 0                                                    // 00000000BAAC: BF800000
	s_nop 0                                                    // 00000000BAB0: BF800000
	s_nop 0                                                    // 00000000BAB4: BF800000
	s_nop 0                                                    // 00000000BAB8: BF800000
	s_nop 0                                                    // 00000000BABC: BF800000
	s_nop 0                                                    // 00000000BAC0: BF800000
	s_nop 0                                                    // 00000000BAC4: BF800000
	s_nop 0                                                    // 00000000BAC8: BF800000
	s_nop 0                                                    // 00000000BACC: BF800000
	s_nop 0                                                    // 00000000BAD0: BF800000
	s_nop 0                                                    // 00000000BAD4: BF800000
	s_nop 0                                                    // 00000000BAD8: BF800000
	s_nop 0                                                    // 00000000BADC: BF800000
	s_nop 0                                                    // 00000000BAE0: BF800000
	s_nop 0                                                    // 00000000BAE4: BF800000
	s_nop 0                                                    // 00000000BAE8: BF800000
	s_nop 0                                                    // 00000000BAEC: BF800000
	s_nop 0                                                    // 00000000BAF0: BF800000
	s_nop 0                                                    // 00000000BAF4: BF800000
	s_nop 0                                                    // 00000000BAF8: BF800000
	s_nop 0                                                    // 00000000BAFC: BF800000
	s_nop 0                                                    // 00000000BB00: BF800000
	s_nop 0                                                    // 00000000BB04: BF800000
	s_nop 0                                                    // 00000000BB08: BF800000
	s_nop 0                                                    // 00000000BB0C: BF800000
	s_nop 0                                                    // 00000000BB10: BF800000
	s_nop 0                                                    // 00000000BB14: BF800000
	s_nop 0                                                    // 00000000BB18: BF800000
	s_nop 0                                                    // 00000000BB1C: BF800000
	s_nop 0                                                    // 00000000BB20: BF800000
	s_nop 0                                                    // 00000000BB24: BF800000
	s_nop 0                                                    // 00000000BB28: BF800000
	s_nop 0                                                    // 00000000BB2C: BF800000
	s_nop 0                                                    // 00000000BB30: BF800000
	s_nop 0                                                    // 00000000BB34: BF800000
	s_nop 0                                                    // 00000000BB38: BF800000
	s_nop 0                                                    // 00000000BB3C: BF800000
	s_nop 0                                                    // 00000000BB40: BF800000
	s_nop 0                                                    // 00000000BB44: BF800000
	s_nop 0                                                    // 00000000BB48: BF800000
	s_nop 0                                                    // 00000000BB4C: BF800000
	s_nop 0                                                    // 00000000BB50: BF800000
	s_nop 0                                                    // 00000000BB54: BF800000
	s_nop 0                                                    // 00000000BB58: BF800000
	s_nop 0                                                    // 00000000BB5C: BF800000
	s_nop 0                                                    // 00000000BB60: BF800000
	s_nop 0                                                    // 00000000BB64: BF800000
	s_nop 0                                                    // 00000000BB68: BF800000
	s_nop 0                                                    // 00000000BB6C: BF800000
	s_nop 0                                                    // 00000000BB70: BF800000
	s_nop 0                                                    // 00000000BB74: BF800000
	s_nop 0                                                    // 00000000BB78: BF800000
	s_nop 0                                                    // 00000000BB7C: BF800000
	s_nop 0                                                    // 00000000BB80: BF800000
	s_nop 0                                                    // 00000000BB84: BF800000
	s_nop 0                                                    // 00000000BB88: BF800000
	s_nop 0                                                    // 00000000BB8C: BF800000
	s_nop 0                                                    // 00000000BB90: BF800000
	s_nop 0                                                    // 00000000BB94: BF800000
	s_nop 0                                                    // 00000000BB98: BF800000
	s_nop 0                                                    // 00000000BB9C: BF800000
	s_nop 0                                                    // 00000000BBA0: BF800000
	s_nop 0                                                    // 00000000BBA4: BF800000
	s_nop 0                                                    // 00000000BBA8: BF800000
	s_nop 0                                                    // 00000000BBAC: BF800000
	s_nop 0                                                    // 00000000BBB0: BF800000
	s_nop 0                                                    // 00000000BBB4: BF800000
	s_nop 0                                                    // 00000000BBB8: BF800000
	s_nop 0                                                    // 00000000BBBC: BF800000
