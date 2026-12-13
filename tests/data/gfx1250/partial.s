
/data/gfx1250/partial.co:	file format elf64-amdgpu

Disassembly of section .text:

0000000000001900 <sizes>:
	s_clause 0x1                                               // 000000001900: BF850001
	s_load_b64 s[2:3], s[0:1], 0x18                            // 000000001904: F4002080 F8000018
	s_load_b96 s[4:6], s[0:1], 0x8                             // 00000000190C: F400A100 F8000008
	s_bfe_u32 s8, ttmp6, 0x4000c                               // 000000001914: 9308FF72 0004000C
	s_bfe_u32 s10, ttmp6, 0x40010                              // 00000000191C: 930AFF72 00040010
	s_add_co_i32 s8, s8, 1                                     // 000000001924: 81088108
	s_add_co_i32 s10, s10, 1                                   // 000000001928: 810A810A
	s_and_b32 s7, ttmp6, 15                                    // 00000000192C: 8B078F72
	s_bfe_u32 s11, ttmp6, 0x40004                              // 000000001930: 930BFF72 00040004
	s_mul_i32 s8, ttmp9, s8                                    // 000000001938: 96080875
	s_mul_i32 s10, ttmp7, s10                                  // 00000000193C: 960A0A73
	s_getreg_b32 s12, hwreg(HW_REG_IB_STS2, 6, 4)              // 000000001940: B88C199C
	s_add_co_i32 s7, s7, s8                                    // 000000001944: 81070807
	s_add_co_i32 s11, s11, s10                                 // 000000001948: 810B0A0B
	s_cmp_eq_u32 s12, 0                                        // 00000000194C: BF06800C
	v_bfe_u32 v4, v0, 10, 10                                   // 000000001950: D6100004 02291500
	s_cselect_b32 s12, ttmp9, s7                               // 000000001958: 980C0775
	s_cselect_b32 s13, ttmp7, s11                              // 00000000195C: 980D0B73
	s_mov_b32 s9, 0                                            // 000000001960: BE890080
	s_add_nc_u64 s[10:11], s[0:1], 24                          // 000000001964: A98A9800
	v_and_b32_e32 v5, 0x3ff, v0                                // 000000001968: 360A00FF 000003FF
	s_wait_kmcnt 0x0                                           // 000000001970: BFC70000
	s_cmp_lt_u32 s12, s2                                       // 000000001974: BF0A020C
	v_mad_u32 v1, s6, s13, v4                                  // 000000001978: D6350001 04101A06
	s_cselect_b32 s8, 12, 18                                   // 000000001980: 9808928C
	s_cmp_lt_u32 s13, s3                                       // 000000001984: BF0A030D
	s_add_nc_u64 s[6:7], s[10:11], s[8:9]                      // 000000001988: A986080A
	v_mad_u32 v0, s5, s12, v5                                  // 00000000198C: D6350000 04141805
	s_load_u16 s14, s[6:7], 0x0                                // 000000001994: F4016383 F8000000
	s_cselect_b32 s8, 14, 20                                   // 00000000199C: 9808948E
	s_wait_xcnt 0x0                                            // 0000000019A0: BFC50000
	s_load_b64 s[6:7], s[0:1], 0x0                             // 0000000019A4: F4002180 F8000000
	s_delay_alu instid0(VALU_DEP_2) | instskip(SKIP_1) | instid1(VALU_DEP_1)// 0000000019AC: BF8700A2
	v_mul_lo_u32 v1, v1, s4                                    // 0000000019B0: D72C0001 00000901
	s_add_nc_u64 s[4:5], s[10:11], s[8:9]                      // 0000000019B8: A984080A
	v_add_lshl_u32 v0, v0, v1, 2                               // 0000000019BC: D6470000 020A0300
	s_wait_kmcnt 0x0                                           // 0000000019C4: BFC70000
	v_mov_b32_e32 v1, s14                                      // 0000000019C8: 7E02020E
	v_mad_u32_u24 v5, v4, s14, v5                              // 0000000019CC: D60B0005 04141D04
	global_store_b32 v0, v1, s[6:7] scale_offset               // 0000000019D4: EE068006 00810000 00000000
	s_load_u16 s4, s[4:5], 0x0                                 // 0000000019E0: F4016102 F8000000
	v_mov_b32_e32 v1, 0                                        // 0000000019E8: 7E020280
	s_delay_alu instid0(VALU_DEP_1)                            // 0000000019EC: BF870001
	v_lshl_add_u64 v[2:3], v[0:1], 2, s[6:7]                   // 0000000019F0: D6520002 00190500
	s_wait_kmcnt 0x0                                           // 0000000019F8: BFC70000
	v_mov_b32_e32 v4, s4                                       // 0000000019FC: 7E080204
	global_store_b64 v[2:3], v[4:5], off offset:4              // 000000001A00: EE06C07C 02000000 00000402
	global_load_b32 v1, v1, s[0:1] offset:42                   // 000000001A0C: EE050000 00000001 00002A01
	s_wait_loadcnt 0x0                                         // 000000001A18: BFC00000
	v_readfirstlane_b32 s0, v1                                 // 000000001A1C: 7E000501
	v_mbcnt_lo_u32_b32 v1, -1, 0                               // 000000001A20: D71F0001 000100C1
	s_and_b32 s1, s0, 0xffff                                   // 000000001A28: 8B01FF00 0000FFFF
	s_lshr_b32 s0, s0, 16                                      // 000000001A30: 85009000
	s_cmp_lg_u32 s1, 0                                         // 000000001A34: BF078001
	s_cselect_b32 s1, -1, 0                                    // 000000001A38: 980180C1
	s_delay_alu instid0(SALU_CYCLE_1) | instskip(SKIP_1) | instid1(SALU_CYCLE_1)// 000000001A3C: BF8704A9
	s_cmp_lg_u32 s1, 0                                         // 000000001A40: BF078001
	s_add_co_ci_u32 s1, s2, 0                                  // 000000001A44: 82018002
	s_lshl_b32 s1, s1, 8                                       // 000000001A48: 84018801
	s_cmp_lg_u32 s0, 0                                         // 000000001A4C: BF078000
	s_cselect_b32 s0, -1, 0                                    // 000000001A50: 980080C1
	s_delay_alu instid0(SALU_CYCLE_1) | instskip(SKIP_1) | instid1(SALU_CYCLE_1)// 000000001A54: BF8704A9
	s_cmp_lg_u32 s0, 0                                         // 000000001A58: BF078000
	s_add_co_ci_u32 s0, s3, 0                                  // 000000001A5C: 82008003
	s_lshl_b32 s0, s0, 16                                      // 000000001A60: 84009000
	s_delay_alu instid0(SALU_CYCLE_1)                          // 000000001A64: BF870009
	v_or3_b32 v1, s1, v1, s0                                   // 000000001A68: D6580001 00020201
	global_store_b32 v0, v1, s[6:7] offset:12 scale_offset     // 000000001A70: EE068006 00810000 00000C00
	s_endpgm                                                   // 000000001A7C: BFB00000
	s_code_end                                                 // 000000001A80: BF9F0000
	s_code_end                                                 // 000000001A84: BF9F0000
	s_code_end                                                 // 000000001A88: BF9F0000
	s_code_end                                                 // 000000001A8C: BF9F0000
	s_code_end                                                 // 000000001A90: BF9F0000
	s_code_end                                                 // 000000001A94: BF9F0000
	s_code_end                                                 // 000000001A98: BF9F0000
	s_code_end                                                 // 000000001A9C: BF9F0000
	s_code_end                                                 // 000000001AA0: BF9F0000
	s_code_end                                                 // 000000001AA4: BF9F0000
	s_code_end                                                 // 000000001AA8: BF9F0000
	s_code_end                                                 // 000000001AAC: BF9F0000
	s_code_end                                                 // 000000001AB0: BF9F0000
	s_code_end                                                 // 000000001AB4: BF9F0000
	s_code_end                                                 // 000000001AB8: BF9F0000
	s_code_end                                                 // 000000001ABC: BF9F0000
	s_code_end                                                 // 000000001AC0: BF9F0000
	s_code_end                                                 // 000000001AC4: BF9F0000
	s_code_end                                                 // 000000001AC8: BF9F0000
	s_code_end                                                 // 000000001ACC: BF9F0000
	s_code_end                                                 // 000000001AD0: BF9F0000
	s_code_end                                                 // 000000001AD4: BF9F0000
	s_code_end                                                 // 000000001AD8: BF9F0000
	s_code_end                                                 // 000000001ADC: BF9F0000
	s_code_end                                                 // 000000001AE0: BF9F0000
	s_code_end                                                 // 000000001AE4: BF9F0000
	s_code_end                                                 // 000000001AE8: BF9F0000
	s_code_end                                                 // 000000001AEC: BF9F0000
	s_code_end                                                 // 000000001AF0: BF9F0000
	s_code_end                                                 // 000000001AF4: BF9F0000
	s_code_end                                                 // 000000001AF8: BF9F0000
	s_code_end                                                 // 000000001AFC: BF9F0000
	s_code_end                                                 // 000000001B00: BF9F0000
	s_code_end                                                 // 000000001B04: BF9F0000
	s_code_end                                                 // 000000001B08: BF9F0000
	s_code_end                                                 // 000000001B0C: BF9F0000
	s_code_end                                                 // 000000001B10: BF9F0000
	s_code_end                                                 // 000000001B14: BF9F0000
	s_code_end                                                 // 000000001B18: BF9F0000
	s_code_end                                                 // 000000001B1C: BF9F0000
	s_code_end                                                 // 000000001B20: BF9F0000
	s_code_end                                                 // 000000001B24: BF9F0000
	s_code_end                                                 // 000000001B28: BF9F0000
	s_code_end                                                 // 000000001B2C: BF9F0000
	s_code_end                                                 // 000000001B30: BF9F0000
	s_code_end                                                 // 000000001B34: BF9F0000
	s_code_end                                                 // 000000001B38: BF9F0000
	s_code_end                                                 // 000000001B3C: BF9F0000
	s_code_end                                                 // 000000001B40: BF9F0000
	s_code_end                                                 // 000000001B44: BF9F0000
	s_code_end                                                 // 000000001B48: BF9F0000
	s_code_end                                                 // 000000001B4C: BF9F0000
	s_code_end                                                 // 000000001B50: BF9F0000
	s_code_end                                                 // 000000001B54: BF9F0000
	s_code_end                                                 // 000000001B58: BF9F0000
	s_code_end                                                 // 000000001B5C: BF9F0000
	s_code_end                                                 // 000000001B60: BF9F0000
	s_code_end                                                 // 000000001B64: BF9F0000
	s_code_end                                                 // 000000001B68: BF9F0000
	s_code_end                                                 // 000000001B6C: BF9F0000
	s_code_end                                                 // 000000001B70: BF9F0000
	s_code_end                                                 // 000000001B74: BF9F0000
	s_code_end                                                 // 000000001B78: BF9F0000
	s_code_end                                                 // 000000001B7C: BF9F0000
	s_code_end                                                 // 000000001B80: BF9F0000
	s_code_end                                                 // 000000001B84: BF9F0000
	s_code_end                                                 // 000000001B88: BF9F0000
	s_code_end                                                 // 000000001B8C: BF9F0000
	s_code_end                                                 // 000000001B90: BF9F0000
	s_code_end                                                 // 000000001B94: BF9F0000
	s_code_end                                                 // 000000001B98: BF9F0000
	s_code_end                                                 // 000000001B9C: BF9F0000
	s_code_end                                                 // 000000001BA0: BF9F0000
	s_code_end                                                 // 000000001BA4: BF9F0000
	s_code_end                                                 // 000000001BA8: BF9F0000
	s_code_end                                                 // 000000001BAC: BF9F0000
	s_code_end                                                 // 000000001BB0: BF9F0000
	s_code_end                                                 // 000000001BB4: BF9F0000
	s_code_end                                                 // 000000001BB8: BF9F0000
	s_code_end                                                 // 000000001BBC: BF9F0000
	s_code_end                                                 // 000000001BC0: BF9F0000
	s_code_end                                                 // 000000001BC4: BF9F0000
	s_code_end                                                 // 000000001BC8: BF9F0000
	s_code_end                                                 // 000000001BCC: BF9F0000
	s_code_end                                                 // 000000001BD0: BF9F0000
	s_code_end                                                 // 000000001BD4: BF9F0000
	s_code_end                                                 // 000000001BD8: BF9F0000
	s_code_end                                                 // 000000001BDC: BF9F0000
	s_code_end                                                 // 000000001BE0: BF9F0000
	s_code_end                                                 // 000000001BE4: BF9F0000
	s_code_end                                                 // 000000001BE8: BF9F0000
	s_code_end                                                 // 000000001BEC: BF9F0000
	s_code_end                                                 // 000000001BF0: BF9F0000
	s_code_end                                                 // 000000001BF4: BF9F0000
	s_code_end                                                 // 000000001BF8: BF9F0000
	s_code_end                                                 // 000000001BFC: BF9F0000
