
/data/gfx950/cooperative.co:	file format elf64-amdgpu

Disassembly of section .text:

0000000000001900 <grid_total>:
	s_load_dwordx4 s[4:7], s[0:1], 0x0                         // 000000001900: C00A0100 00000000
	v_and_b32_e32 v1, 0x3ff, v0                                // 000000001908: 260200FF 000003FF
	s_movk_i32 s3, 0x3ff                                       // 000000001910: B00303FF
	v_cmp_eq_u32_e32 vcc, 0, v1                                // 000000001914: 7D940280
	s_and_saveexec_b64 s[8:9], vcc                             // 000000001918: BE88206A
	s_cbranch_execz 17                                         // 00000000191C: BF880011 <grid_total+0x64>
	s_mov_b64 s[10:11], exec                                   // 000000001920: BE8A017E
	v_mbcnt_lo_u32_b32 v2, s10, 0                              // 000000001924: D28C0002 0001000A
	v_mbcnt_hi_u32_b32 v2, s11, v2                             // 00000000192C: D28D0002 0002040B
	v_cmp_eq_u32_e32 vcc, 0, v2                                // 000000001934: 7D940480
	s_and_b64 s[12:13], exec, vcc                              // 000000001938: 868C6A7E
	s_mov_b64 exec, s[12:13]                                   // 00000000193C: BEFE010C
	s_cbranch_execz 8                                          // 000000001940: BF880008 <grid_total+0x64>
	s_add_i32 s12, s2, 1                                       // 000000001944: 810C8102
	s_bcnt1_i32_b64 s10, s[10:11]                              // 000000001948: BE8A0D0A
	s_mul_i32 s10, s12, s10                                    // 00000000194C: 920A0A0C
	v_mov_b32_e32 v2, 0                                        // 000000001950: 7E040280
	v_mov_b32_e32 v3, s10                                      // 000000001954: 7E06020A
	s_waitcnt lgkmcnt(0)                                       // 000000001958: BF8CC07F
	global_atomic_add v2, v3, s[4:5]                           // 00000000195C: DD088000 00040302
	s_or_b64 exec, exec, s[8:9]                                // 000000001964: 87FE087E
	v_lshrrev_b32_e32 v2, 20, v0                               // 000000001968: 20040094
	v_lshrrev_b32_e32 v0, 10, v0                               // 00000000196C: 2000008A
	v_or_b32_e32 v0, v0, v2                                    // 000000001970: 28000500
	s_add_u32 s0, s0, 16                                       // 000000001974: 80009000
	v_and_or_b32 v0, v0, s3, v1                                // 000000001978: D2010000 04040700
	s_addc_u32 s1, s1, 0                                       // 000000001980: 82018001
	v_cmp_eq_u32_e32 vcc, 0, v0                                // 000000001984: 7D940080
	s_waitcnt lgkmcnt(0)                                       // 000000001988: BF8CC07F
	s_barrier                                                  // 00000000198C: BF8A0000
	s_and_saveexec_b64 s[8:9], vcc                             // 000000001990: BE88206A
	s_cbranch_execz 73                                         // 000000001994: BF880049 <grid_total+0x1bc>
	buffer_wbl2 sc1                                            // 000000001998: E0A08000 00000000
	s_waitcnt vmcnt(0)                                         // 0000000019A0: BF8C0F70
	s_load_dwordx2 s[10:11], s[0:1], 0x58                      // 0000000019A4: C0060280 00000058
	v_mov_b32_e32 v3, 0                                        // 0000000019AC: 7E060280
	s_mov_b64 s[12:13], exec                                   // 0000000019B0: BE8C017E
	v_mbcnt_lo_u32_b32 v2, s12, 0                              // 0000000019B4: D28C0002 0001000C
	v_mbcnt_hi_u32_b32 v2, s13, v2                             // 0000000019BC: D28D0002 0002040D
	s_waitcnt lgkmcnt(0)                                       // 0000000019C4: BF8CC07F
	global_load_dword v0, v3, s[10:11] offset:40               // 0000000019C8: DC508028 000A0003
	v_cmp_eq_u32_e32 vcc, 0, v2                                // 0000000019D0: 7D940480
	s_and_saveexec_b64 s[14:15], vcc                           // 0000000019D4: BE8E206A
	s_cbranch_execz 4                                          // 0000000019D8: BF880004 <grid_total+0xec>
	s_bcnt1_i32_b64 s3, s[12:13]                               // 0000000019DC: BE830D0C
	v_mov_b32_e32 v4, s3                                       // 0000000019E0: 7E080203
	global_atomic_add v4, v3, v4, s[10:11] offset:32 sc0       // 0000000019E4: DD098020 040A0403
	s_or_b64 exec, exec, s[14:15]                              // 0000000019EC: 87FE0E7E
	s_waitcnt vmcnt(0)                                         // 0000000019F0: BF8C0F70
	v_readfirstlane_b32 s3, v4                                 // 0000000019F4: 7E060504
	v_add_u32_e32 v3, -1, v0                                   // 0000000019F8: 680600C1
	s_nop 0                                                    // 0000000019FC: BF800000
	v_add_u32_e32 v2, s3, v2                                   // 000000001A00: 68040403
	v_cmp_eq_u32_sdwa s[14:15], v2, v3 src0_sel:WORD_0 src1_sel:DWORD// 000000001A04: 7D9406F9 06048E02
	s_and_saveexec_b64 s[12:13], s[14:15]                      // 000000001A0C: BE8C200E
	s_cbranch_execz 17                                         // 000000001A10: BF880011 <grid_total+0x158>
	s_mov_b64 s[14:15], exec                                   // 000000001A14: BE8E017E
	v_mbcnt_lo_u32_b32 v3, s14, 0                              // 000000001A18: D28C0003 0001000E
	v_mbcnt_hi_u32_b32 v3, s15, v3                             // 000000001A20: D28D0003 0002060F
	v_cmp_eq_u32_e32 vcc, 0, v3                                // 000000001A28: 7D940680
	s_and_b64 s[16:17], exec, vcc                              // 000000001A2C: 86906A7E
	s_mov_b64 exec, s[16:17]                                   // 000000001A30: BEFE0110
	s_cbranch_execz 8                                          // 000000001A34: BF880008 <grid_total+0x158>
	v_sub_u32_e32 v0, 0x10000, v0                              // 000000001A38: 6A0000FF 00010000
	s_bcnt1_i32_b64 s3, s[14:15]                               // 000000001A40: BE830D0E
	v_mul_lo_u32 v0, v0, s3                                    // 000000001A44: D2850000 00000700
	v_mov_b32_e32 v3, 0                                        // 000000001A4C: 7E060280
	global_atomic_add v3, v0, s[10:11] offset:32               // 000000001A50: DD088020 000A0003
	s_or_b64 exec, exec, s[12:13]                              // 000000001A58: 87FE0C7E
	v_mov_b32_e32 v0, 0                                        // 000000001A5C: 7E000280
	global_load_dword v3, v0, s[10:11] offset:32 sc1           // 000000001A60: DE508020 030A0000
	v_and_b32_e32 v2, 0xffff0000, v2                           // 000000001A68: 260404FF FFFF0000
	s_waitcnt vmcnt(0)                                         // 000000001A70: BF8C0F70
	v_and_b32_e32 v3, 0xffff0000, v3                           // 000000001A74: 260606FF FFFF0000
	v_cmp_eq_u32_e32 vcc, v3, v2                               // 000000001A7C: 7D940503
	s_and_b64 exec, exec, vcc                                  // 000000001A80: 86FE6A7E
	s_cbranch_execz 11                                         // 000000001A84: BF88000B <grid_total+0x1b4>
	s_mov_b64 s[12:13], 0                                      // 000000001A88: BE8C0180
	s_sleep 1                                                  // 000000001A8C: BF8E0001
	global_load_dword v3, v0, s[10:11] offset:32 sc1           // 000000001A90: DE508020 030A0000
	s_waitcnt vmcnt(0)                                         // 000000001A98: BF8C0F70
	v_and_b32_e32 v3, 0xffff0000, v3                           // 000000001A9C: 260606FF FFFF0000
	v_cmp_ne_u32_e32 vcc, v3, v2                               // 000000001AA4: 7D9A0503
	s_or_b64 s[12:13], vcc, s[12:13]                           // 000000001AA8: 878C0C6A
	s_andn2_b64 exec, exec, s[12:13]                           // 000000001AAC: 89FE0C7E
	s_cbranch_execnz 65526                                     // 000000001AB0: BF89FFF6 <grid_total+0x18c>
	buffer_inv sc1                                             // 000000001AB4: E0A48000 00000000
	s_or_b64 exec, exec, s[8:9]                                // 000000001ABC: 87FE087E
	v_mbcnt_lo_u32_b32 v0, exec_lo, 0                          // 000000001AC0: D28C0000 0001007E
	v_mbcnt_hi_u32_b32 v0, exec_hi, v0                         // 000000001AC8: D28D0000 0002007F
	v_cmp_eq_u32_e32 vcc, 0, v0                                // 000000001AD0: 7D940080
	s_barrier                                                  // 000000001AD4: BF8A0000
	s_and_saveexec_b64 s[8:9], vcc                             // 000000001AD8: BE88206A
	s_cbranch_execz 3                                          // 000000001ADC: BF880003 <grid_total+0x1ec>
	v_mov_b32_e32 v0, 0                                        // 000000001AE0: 7E000280
	global_load_dword v0, v0, s[4:5] sc1                       // 000000001AE4: DE508000 00040000
	s_or_b64 exec, exec, s[8:9]                                // 000000001AEC: 87FE087E
	s_load_dword s0, s[0:1], 0xc                               // 000000001AF0: C0020000 0000000C
	v_mov_b32_e32 v2, s6                                       // 000000001AF8: 7E040206
	v_mov_b32_e32 v3, s7                                       // 000000001AFC: 7E060207
	s_waitcnt vmcnt(0)                                         // 000000001B00: BF8C0F70
	v_readfirstlane_b32 s1, v0                                 // 000000001B04: 7E020500
	v_mov_b32_e32 v5, 0                                        // 000000001B08: 7E0A0280
	s_waitcnt lgkmcnt(0)                                       // 000000001B0C: BF8CC07F
	s_and_b32 s0, s0, 0xffff                                   // 000000001B10: 8600FF00 0000FFFF
	s_mul_i32 s2, s2, s0                                       // 000000001B18: 92020002
	v_add_u32_e32 v4, s2, v1                                   // 000000001B1C: 68080202
	v_lshl_add_u64 v[0:1], v[4:5], 2, v[2:3]                   // 000000001B20: D2080000 04090504
	v_mov_b32_e32 v2, s1                                       // 000000001B28: 7E040201
	global_store_dword v[0:1], v2, off                         // 000000001B2C: DC708000 007F0200
	s_endpgm                                                   // 000000001B34: BF810000
	s_nop 0                                                    // 000000001B38: BF800000
	s_nop 0                                                    // 000000001B3C: BF800000
	s_nop 0                                                    // 000000001B40: BF800000
	s_nop 0                                                    // 000000001B44: BF800000
	s_nop 0                                                    // 000000001B48: BF800000
	s_nop 0                                                    // 000000001B4C: BF800000
	s_nop 0                                                    // 000000001B50: BF800000
	s_nop 0                                                    // 000000001B54: BF800000
	s_nop 0                                                    // 000000001B58: BF800000
	s_nop 0                                                    // 000000001B5C: BF800000
	s_nop 0                                                    // 000000001B60: BF800000
	s_nop 0                                                    // 000000001B64: BF800000
	s_nop 0                                                    // 000000001B68: BF800000
	s_nop 0                                                    // 000000001B6C: BF800000
	s_nop 0                                                    // 000000001B70: BF800000
	s_nop 0                                                    // 000000001B74: BF800000
	s_nop 0                                                    // 000000001B78: BF800000
	s_nop 0                                                    // 000000001B7C: BF800000
	s_nop 0                                                    // 000000001B80: BF800000
	s_nop 0                                                    // 000000001B84: BF800000
	s_nop 0                                                    // 000000001B88: BF800000
	s_nop 0                                                    // 000000001B8C: BF800000
	s_nop 0                                                    // 000000001B90: BF800000
	s_nop 0                                                    // 000000001B94: BF800000
	s_nop 0                                                    // 000000001B98: BF800000
	s_nop 0                                                    // 000000001B9C: BF800000
	s_nop 0                                                    // 000000001BA0: BF800000
	s_nop 0                                                    // 000000001BA4: BF800000
	s_nop 0                                                    // 000000001BA8: BF800000
	s_nop 0                                                    // 000000001BAC: BF800000
	s_nop 0                                                    // 000000001BB0: BF800000
	s_nop 0                                                    // 000000001BB4: BF800000
	s_nop 0                                                    // 000000001BB8: BF800000
	s_nop 0                                                    // 000000001BBC: BF800000
	s_nop 0                                                    // 000000001BC0: BF800000
	s_nop 0                                                    // 000000001BC4: BF800000
	s_nop 0                                                    // 000000001BC8: BF800000
	s_nop 0                                                    // 000000001BCC: BF800000
	s_nop 0                                                    // 000000001BD0: BF800000
	s_nop 0                                                    // 000000001BD4: BF800000
	s_nop 0                                                    // 000000001BD8: BF800000
	s_nop 0                                                    // 000000001BDC: BF800000
	s_nop 0                                                    // 000000001BE0: BF800000
	s_nop 0                                                    // 000000001BE4: BF800000
	s_nop 0                                                    // 000000001BE8: BF800000
	s_nop 0                                                    // 000000001BEC: BF800000
	s_nop 0                                                    // 000000001BF0: BF800000
	s_nop 0                                                    // 000000001BF4: BF800000
	s_nop 0                                                    // 000000001BF8: BF800000
	s_nop 0                                                    // 000000001BFC: BF800000
	s_nop 0                                                    // 000000001C00: BF800000
	s_nop 0                                                    // 000000001C04: BF800000
	s_nop 0                                                    // 000000001C08: BF800000
	s_nop 0                                                    // 000000001C0C: BF800000
	s_nop 0                                                    // 000000001C10: BF800000
	s_nop 0                                                    // 000000001C14: BF800000
	s_nop 0                                                    // 000000001C18: BF800000
	s_nop 0                                                    // 000000001C1C: BF800000
	s_nop 0                                                    // 000000001C20: BF800000
	s_nop 0                                                    // 000000001C24: BF800000
	s_nop 0                                                    // 000000001C28: BF800000
	s_nop 0                                                    // 000000001C2C: BF800000
	s_nop 0                                                    // 000000001C30: BF800000
	s_nop 0                                                    // 000000001C34: BF800000
	s_nop 0                                                    // 000000001C38: BF800000
	s_nop 0                                                    // 000000001C3C: BF800000
	s_nop 0                                                    // 000000001C40: BF800000
	s_nop 0                                                    // 000000001C44: BF800000
	s_nop 0                                                    // 000000001C48: BF800000
	s_nop 0                                                    // 000000001C4C: BF800000
	s_nop 0                                                    // 000000001C50: BF800000
	s_nop 0                                                    // 000000001C54: BF800000
	s_nop 0                                                    // 000000001C58: BF800000
	s_nop 0                                                    // 000000001C5C: BF800000
	s_nop 0                                                    // 000000001C60: BF800000
	s_nop 0                                                    // 000000001C64: BF800000
	s_nop 0                                                    // 000000001C68: BF800000
	s_nop 0                                                    // 000000001C6C: BF800000
	s_nop 0                                                    // 000000001C70: BF800000
	s_nop 0                                                    // 000000001C74: BF800000
	s_nop 0                                                    // 000000001C78: BF800000
	s_nop 0                                                    // 000000001C7C: BF800000
	s_nop 0                                                    // 000000001C80: BF800000
	s_nop 0                                                    // 000000001C84: BF800000
	s_nop 0                                                    // 000000001C88: BF800000
	s_nop 0                                                    // 000000001C8C: BF800000
	s_nop 0                                                    // 000000001C90: BF800000
	s_nop 0                                                    // 000000001C94: BF800000
	s_nop 0                                                    // 000000001C98: BF800000
	s_nop 0                                                    // 000000001C9C: BF800000
	s_nop 0                                                    // 000000001CA0: BF800000
	s_nop 0                                                    // 000000001CA4: BF800000
	s_nop 0                                                    // 000000001CA8: BF800000
	s_nop 0                                                    // 000000001CAC: BF800000
	s_nop 0                                                    // 000000001CB0: BF800000
	s_nop 0                                                    // 000000001CB4: BF800000
	s_nop 0                                                    // 000000001CB8: BF800000
	s_nop 0                                                    // 000000001CBC: BF800000
	s_nop 0                                                    // 000000001CC0: BF800000
	s_nop 0                                                    // 000000001CC4: BF800000
	s_nop 0                                                    // 000000001CC8: BF800000
	s_nop 0                                                    // 000000001CCC: BF800000
	s_nop 0                                                    // 000000001CD0: BF800000
	s_nop 0                                                    // 000000001CD4: BF800000
	s_nop 0                                                    // 000000001CD8: BF800000
	s_nop 0                                                    // 000000001CDC: BF800000
	s_nop 0                                                    // 000000001CE0: BF800000
	s_nop 0                                                    // 000000001CE4: BF800000
	s_nop 0                                                    // 000000001CE8: BF800000
	s_nop 0                                                    // 000000001CEC: BF800000
	s_nop 0                                                    // 000000001CF0: BF800000
	s_nop 0                                                    // 000000001CF4: BF800000
	s_nop 0                                                    // 000000001CF8: BF800000
	s_nop 0                                                    // 000000001CFC: BF800000
	s_nop 0                                                    // 000000001D00: BF800000
	s_nop 0                                                    // 000000001D04: BF800000
	s_nop 0                                                    // 000000001D08: BF800000
	s_nop 0                                                    // 000000001D0C: BF800000
	s_nop 0                                                    // 000000001D10: BF800000
	s_nop 0                                                    // 000000001D14: BF800000
	s_nop 0                                                    // 000000001D18: BF800000
	s_nop 0                                                    // 000000001D1C: BF800000
	s_nop 0                                                    // 000000001D20: BF800000
	s_nop 0                                                    // 000000001D24: BF800000
	s_nop 0                                                    // 000000001D28: BF800000
	s_nop 0                                                    // 000000001D2C: BF800000
	s_nop 0                                                    // 000000001D30: BF800000
	s_nop 0                                                    // 000000001D34: BF800000
	s_nop 0                                                    // 000000001D38: BF800000
	s_nop 0                                                    // 000000001D3C: BF800000
	s_nop 0                                                    // 000000001D40: BF800000
	s_nop 0                                                    // 000000001D44: BF800000
	s_nop 0                                                    // 000000001D48: BF800000
	s_nop 0                                                    // 000000001D4C: BF800000
	s_nop 0                                                    // 000000001D50: BF800000
	s_nop 0                                                    // 000000001D54: BF800000
	s_nop 0                                                    // 000000001D58: BF800000
	s_nop 0                                                    // 000000001D5C: BF800000
	s_nop 0                                                    // 000000001D60: BF800000
	s_nop 0                                                    // 000000001D64: BF800000
	s_nop 0                                                    // 000000001D68: BF800000
	s_nop 0                                                    // 000000001D6C: BF800000
	s_nop 0                                                    // 000000001D70: BF800000
	s_nop 0                                                    // 000000001D74: BF800000
	s_nop 0                                                    // 000000001D78: BF800000
	s_nop 0                                                    // 000000001D7C: BF800000
	s_nop 0                                                    // 000000001D80: BF800000
	s_nop 0                                                    // 000000001D84: BF800000
	s_nop 0                                                    // 000000001D88: BF800000
	s_nop 0                                                    // 000000001D8C: BF800000
	s_nop 0                                                    // 000000001D90: BF800000
	s_nop 0                                                    // 000000001D94: BF800000
	s_nop 0                                                    // 000000001D98: BF800000
	s_nop 0                                                    // 000000001D9C: BF800000
	s_nop 0                                                    // 000000001DA0: BF800000
	s_nop 0                                                    // 000000001DA4: BF800000
	s_nop 0                                                    // 000000001DA8: BF800000
	s_nop 0                                                    // 000000001DAC: BF800000
	s_nop 0                                                    // 000000001DB0: BF800000
	s_nop 0                                                    // 000000001DB4: BF800000
	s_nop 0                                                    // 000000001DB8: BF800000
	s_nop 0                                                    // 000000001DBC: BF800000
	s_nop 0                                                    // 000000001DC0: BF800000
	s_nop 0                                                    // 000000001DC4: BF800000
	s_nop 0                                                    // 000000001DC8: BF800000
	s_nop 0                                                    // 000000001DCC: BF800000
	s_nop 0                                                    // 000000001DD0: BF800000
	s_nop 0                                                    // 000000001DD4: BF800000
	s_nop 0                                                    // 000000001DD8: BF800000
	s_nop 0                                                    // 000000001DDC: BF800000
	s_nop 0                                                    // 000000001DE0: BF800000
	s_nop 0                                                    // 000000001DE4: BF800000
	s_nop 0                                                    // 000000001DE8: BF800000
	s_nop 0                                                    // 000000001DEC: BF800000
	s_nop 0                                                    // 000000001DF0: BF800000
	s_nop 0                                                    // 000000001DF4: BF800000
	s_nop 0                                                    // 000000001DF8: BF800000
	s_nop 0                                                    // 000000001DFC: BF800000
	s_nop 0                                                    // 000000001E00: BF800000
	s_nop 0                                                    // 000000001E04: BF800000
	s_nop 0                                                    // 000000001E08: BF800000
	s_nop 0                                                    // 000000001E0C: BF800000
	s_nop 0                                                    // 000000001E10: BF800000
	s_nop 0                                                    // 000000001E14: BF800000
	s_nop 0                                                    // 000000001E18: BF800000
	s_nop 0                                                    // 000000001E1C: BF800000
	s_nop 0                                                    // 000000001E20: BF800000
	s_nop 0                                                    // 000000001E24: BF800000
	s_nop 0                                                    // 000000001E28: BF800000
	s_nop 0                                                    // 000000001E2C: BF800000
	s_nop 0                                                    // 000000001E30: BF800000
	s_nop 0                                                    // 000000001E34: BF800000
	s_nop 0                                                    // 000000001E38: BF800000
	s_nop 0                                                    // 000000001E3C: BF800000
	s_nop 0                                                    // 000000001E40: BF800000
	s_nop 0                                                    // 000000001E44: BF800000
	s_nop 0                                                    // 000000001E48: BF800000
	s_nop 0                                                    // 000000001E4C: BF800000
	s_nop 0                                                    // 000000001E50: BF800000
	s_nop 0                                                    // 000000001E54: BF800000
	s_nop 0                                                    // 000000001E58: BF800000
	s_nop 0                                                    // 000000001E5C: BF800000
	s_nop 0                                                    // 000000001E60: BF800000
	s_nop 0                                                    // 000000001E64: BF800000
	s_nop 0                                                    // 000000001E68: BF800000
	s_nop 0                                                    // 000000001E6C: BF800000
	s_nop 0                                                    // 000000001E70: BF800000
	s_nop 0                                                    // 000000001E74: BF800000
	s_nop 0                                                    // 000000001E78: BF800000
	s_nop 0                                                    // 000000001E7C: BF800000
	s_nop 0                                                    // 000000001E80: BF800000
	s_nop 0                                                    // 000000001E84: BF800000
	s_nop 0                                                    // 000000001E88: BF800000
	s_nop 0                                                    // 000000001E8C: BF800000
	s_nop 0                                                    // 000000001E90: BF800000
	s_nop 0                                                    // 000000001E94: BF800000
	s_nop 0                                                    // 000000001E98: BF800000
	s_nop 0                                                    // 000000001E9C: BF800000
	s_nop 0                                                    // 000000001EA0: BF800000
	s_nop 0                                                    // 000000001EA4: BF800000
	s_nop 0                                                    // 000000001EA8: BF800000
	s_nop 0                                                    // 000000001EAC: BF800000
	s_nop 0                                                    // 000000001EB0: BF800000
	s_nop 0                                                    // 000000001EB4: BF800000
	s_nop 0                                                    // 000000001EB8: BF800000
	s_nop 0                                                    // 000000001EBC: BF800000
	s_nop 0                                                    // 000000001EC0: BF800000
	s_nop 0                                                    // 000000001EC4: BF800000
	s_nop 0                                                    // 000000001EC8: BF800000
	s_nop 0                                                    // 000000001ECC: BF800000
	s_nop 0                                                    // 000000001ED0: BF800000
	s_nop 0                                                    // 000000001ED4: BF800000
	s_nop 0                                                    // 000000001ED8: BF800000
	s_nop 0                                                    // 000000001EDC: BF800000
	s_nop 0                                                    // 000000001EE0: BF800000
	s_nop 0                                                    // 000000001EE4: BF800000
	s_nop 0                                                    // 000000001EE8: BF800000
	s_nop 0                                                    // 000000001EEC: BF800000
	s_nop 0                                                    // 000000001EF0: BF800000
	s_nop 0                                                    // 000000001EF4: BF800000
	s_nop 0                                                    // 000000001EF8: BF800000
	s_nop 0                                                    // 000000001EFC: BF800000
	s_nop 0                                                    // 000000001F00: BF800000
	s_nop 0                                                    // 000000001F04: BF800000
	s_nop 0                                                    // 000000001F08: BF800000
	s_nop 0                                                    // 000000001F0C: BF800000
	s_nop 0                                                    // 000000001F10: BF800000
	s_nop 0                                                    // 000000001F14: BF800000
	s_nop 0                                                    // 000000001F18: BF800000
	s_nop 0                                                    // 000000001F1C: BF800000
	s_nop 0                                                    // 000000001F20: BF800000
	s_nop 0                                                    // 000000001F24: BF800000
	s_nop 0                                                    // 000000001F28: BF800000
	s_nop 0                                                    // 000000001F2C: BF800000
	s_nop 0                                                    // 000000001F30: BF800000
	s_nop 0                                                    // 000000001F34: BF800000
	s_nop 0                                                    // 000000001F38: BF800000
	s_nop 0                                                    // 000000001F3C: BF800000
