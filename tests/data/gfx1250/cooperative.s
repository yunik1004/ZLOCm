
/data/gfx1250/cooperative.co:	file format elf64-amdgpu

Disassembly of section .text:

0000000000001900 <grid_total>:
	s_load_b128 s[4:7], s[0:1], 0x0                            // 000000001900: F4004100 F8000000
	s_bfe_u32 s2, ttmp6, 0x4000c                               // 000000001908: 9302FF72 0004000C
	s_and_b32 s3, ttmp6, 15                                    // 000000001910: 8B038F72
	s_add_co_i32 s2, s2, 1                                     // 000000001914: 81028102
	v_and_b32_e32 v1, 0x3ff, v0                                // 000000001918: 360200FF 000003FF
	s_mul_i32 s2, ttmp9, s2                                    // 000000001920: 96020275
	s_delay_alu instid0(SALU_CYCLE_1) | instskip(SKIP_1) | instid1(SALU_CYCLE_1)// 000000001924: BF8704A9
	s_add_co_i32 s3, s3, s2                                    // 000000001928: 81030203
	s_getreg_b32 s2, hwreg(HW_REG_IB_STS2, 6, 4)               // 00000000192C: B882199C
	s_cmp_eq_u32 s2, 0                                         // 000000001930: BF068002
	s_mov_b32 s2, exec_lo                                      // 000000001934: BE82007E
	s_cselect_b32 s8, ttmp9, s3                                // 000000001938: 98080375
	v_cmpx_eq_u32_e32 0, v1                                    // 00000000193C: 7D940280
	s_cbranch_execz 20                                         // 000000001940: BFA50014 <grid_total+0x94>
	s_mov_b32 s3, exec_lo                                      // 000000001944: BE83007E
	s_delay_alu instid0(SALU_CYCLE_1) | instskip(NEXT) | instid1(VALU_DEP_1)// 000000001948: BF870099
	v_mbcnt_lo_u32_b32 v2, s3, 0                               // 00000000194C: D71F0002 00010003
	v_cmp_eq_u32_e32 vcc_lo, 0, v2                             // 000000001954: 7C940480
	s_and_b32 s9, exec_lo, vcc_lo                              // 000000001958: 8B096A7E
	s_delay_alu instid0(SALU_CYCLE_1)                          // 00000000195C: BF870009
	s_mov_b32 exec_lo, s9                                      // 000000001960: BEFE0009
	s_cbranch_execz 11                                         // 000000001964: BFA5000B <grid_total+0x94>
	s_add_co_i32 s9, s8, 1                                     // 000000001968: 81098108
	s_bcnt1_i32_b32 s3, s3                                     // 00000000196C: BE831803
	s_delay_alu instid0(SALU_CYCLE_1) | instskip(NEXT) | instid1(SALU_CYCLE_1)// 000000001970: BF870499
	s_mul_i32 s3, s9, s3                                       // 000000001974: 96030309
	v_dual_mov_b32 v2, 0 :: v_dual_mov_b32 v3, s3              // 000000001978: CA100080 02020003
	s_wait_xcnt 0x0                                            // 000000001980: BFC50000
	s_wait_kmcnt 0x0                                           // 000000001984: BFC70000
	global_atomic_add_u32 v2, v3, s[4:5] scope:SCOPE_DEV       // 000000001988: EE0D4004 01880000 00000002
	s_wait_xcnt 0x0                                            // 000000001994: BFC50000
	s_or_b32 exec_lo, exec_lo, s2                              // 000000001998: 8C7E027E
	v_dual_lshrrev_b32 v2, 20, v0 :: v_dual_lshrrev_b32 v0, 10, v0// 00000000199C: CF555094 0000008A 00000002
	s_add_nc_u64 s[0:1], s[0:1], 16                            // 0000000019A8: A9809000
	s_mov_b32 s9, exec_lo                                      // 0000000019AC: BE89007E
	s_wait_storecnt 0x0                                        // 0000000019B0: BFC10000
	s_barrier_signal -1                                        // 0000000019B4: BE804EC1
	v_or_b32_e32 v0, v0, v2                                    // 0000000019B8: 38000500
	s_barrier_wait 0xffff                                      // 0000000019BC: BF94FFFF
	s_delay_alu instid0(VALU_DEP_1) | instskip(NEXT) | instid1(VALU_DEP_1)// 0000000019C0: BF870091
	v_and_or_b32 v0, 0x3ff, v0, v1                             // 0000000019C4: D6570000 040600FF 000003FF
	v_cmpx_eq_u32_e32 0, v0                                    // 0000000019D0: 7D940080
	s_cbranch_execz 93                                         // 0000000019D4: BFA5005D <grid_total+0x24c>
	global_wb scope:SCOPE_DEV                                  // 0000000019D8: EE0B007C 00080000 00000000
	s_wait_storecnt 0x0                                        // 0000000019E4: BFC10000
	s_load_b64 s[2:3], s[0:1], 0x58                            // 0000000019E8: F4002080 F8000058
	v_mov_b32_e32 v3, 0                                        // 0000000019F0: 7E060280
	s_mov_b32 s10, exec_lo                                     // 0000000019F4: BE8A007E
	s_mov_b32 s11, exec_lo                                     // 0000000019F8: BE8B007E
	v_mbcnt_lo_u32_b32 v2, s10, 0                              // 0000000019FC: D71F0002 0001000A
	s_wait_kmcnt 0x0                                           // 000000001A04: BFC70000
	global_load_b32 v0, v3, s[2:3] offset:40                   // 000000001A08: EE050002 00000000 00002803
	s_wait_xcnt 0x0                                            // 000000001A14: BFC50000
	v_cmpx_eq_u32_e32 0, v2                                    // 000000001A18: 7D940480
	s_cbranch_execz 6                                          // 000000001A1C: BFA50006 <grid_total+0x138>
	s_bcnt1_i32_b32 s10, s10                                   // 000000001A20: BE8A180A
	s_delay_alu instid0(SALU_CYCLE_1)                          // 000000001A24: BF870009
	v_mov_b32_e32 v4, s10                                      // 000000001A28: 7E08020A
	global_atomic_add_u32 v4, v3, v4, s[2:3] offset:32 th:TH_ATOMIC_RETURN scope:SCOPE_DEV// 000000001A2C: EE0D4002 02180004 00002003
	s_wait_xcnt 0x0                                            // 000000001A38: BFC50000
	s_or_b32 exec_lo, exec_lo, s11                             // 000000001A3C: 8C7E0B7E
	s_wait_loadcnt 0x0                                         // 000000001A40: BFC00000
	v_readfirstlane_b32 s10, v4                                // 000000001A44: 7E140504
	s_delay_alu instid0(VALU_DEP_1) | instskip(SKIP_1) | instid1(VALU_DEP_1)// 000000001A48: BF8700A1
	v_dual_add_nc_u32 v4, -1, v0 :: v_dual_add_nc_u32 v2, s10, v2// 000000001A4C: CF4100C1 0000000A 02000204
	s_mov_b32 s10, exec_lo                                     // 000000001A58: BE8A007E
	v_and_b32_e32 v3, 0xffff, v2                               // 000000001A5C: 360604FF 0000FFFF
	s_delay_alu instid0(VALU_DEP_1)                            // 000000001A64: BF870001
	v_cmpx_eq_u32_e64 v3, v4                                   // 000000001A68: D4CA007E 00020903
	s_cbranch_execz 19                                         // 000000001A70: BFA50013 <grid_total+0x1c0>
	s_mov_b32 s11, exec_lo                                     // 000000001A74: BE8B007E
	s_delay_alu instid0(SALU_CYCLE_1) | instskip(NEXT) | instid1(VALU_DEP_1)// 000000001A78: BF870099
	v_mbcnt_lo_u32_b32 v3, s11, 0                              // 000000001A7C: D71F0003 0001000B
	v_cmp_eq_u32_e32 vcc_lo, 0, v3                             // 000000001A84: 7C940680
	s_and_b32 s12, exec_lo, vcc_lo                             // 000000001A88: 8B0C6A7E
	s_delay_alu instid0(SALU_CYCLE_1)                          // 000000001A8C: BF870009
	s_mov_b32 exec_lo, s12                                     // 000000001A90: BEFE000C
	s_cbranch_execz 10                                         // 000000001A94: BFA5000A <grid_total+0x1c0>
	v_dual_mov_b32 v3, 0 :: v_dual_sub_nc_u32 v0, 0x10000, v0  // 000000001A98: CA280080 030000FF 00010000
	s_bcnt1_i32_b32 s11, s11                                   // 000000001AA4: BE8B180B
	s_delay_alu instid0(VALU_DEP_1) | instid1(SALU_CYCLE_1)    // 000000001AA8: BF870481
	v_mul_lo_u32 v0, v0, s11                                   // 000000001AAC: D72C0000 00001700
	global_atomic_add_u32 v3, v0, s[2:3] offset:32 scope:SCOPE_DEV// 000000001AB4: EE0D4002 00080000 00002003
	s_wait_xcnt 0x0                                            // 000000001AC0: BFC50000
	s_or_b32 exec_lo, exec_lo, s10                             // 000000001AC4: 8C7E0A7E
	v_mov_b32_e32 v0, 0                                        // 000000001AC8: 7E000280
	v_and_b32_e32 v2, 0xffff0000, v2                           // 000000001ACC: 360404FF FFFF0000
	global_load_b32 v3, v0, s[2:3] offset:32 scope:SCOPE_DEV   // 000000001AD4: EE050002 00080003 00002000
	s_wait_loadcnt 0x0                                         // 000000001AE0: BFC00000
	v_and_b32_e32 v3, 0xffff0000, v3                           // 000000001AE4: 360606FF FFFF0000
	s_delay_alu instid0(VALU_DEP_1)                            // 000000001AEC: BF870001
	v_cmp_eq_u32_e32 vcc_lo, v3, v2                            // 000000001AF0: 7C940503
	s_wait_xcnt 0x0                                            // 000000001AF4: BFC50000
	s_and_b32 exec_lo, exec_lo, vcc_lo                         // 000000001AF8: 8B7E6A7E
	s_cbranch_execz 14                                         // 000000001AFC: BFA5000E <grid_total+0x238>
	s_mov_b32 s10, 0                                           // 000000001B00: BE8A0080
	s_sleep 1                                                  // 000000001B04: BF830001
	global_load_b32 v3, v0, s[2:3] offset:32 scope:SCOPE_DEV   // 000000001B08: EE050002 00080003 00002000
	s_wait_loadcnt 0x0                                         // 000000001B14: BFC00000
	v_and_b32_e32 v3, 0xffff0000, v3                           // 000000001B18: 360606FF FFFF0000
	s_delay_alu instid0(VALU_DEP_1)                            // 000000001B20: BF870001
	v_cmp_ne_u32_e32 vcc_lo, v3, v2                            // 000000001B24: 7C9A0503
	s_or_b32 s10, vcc_lo, s10                                  // 000000001B28: 8C0A0A6A
	s_wait_xcnt 0x0                                            // 000000001B2C: BFC50000
	s_and_not1_b32 exec_lo, exec_lo, s10                       // 000000001B30: 917E0A7E
	s_cbranch_execnz 65523                                     // 000000001B34: BFA6FFF3 <grid_total+0x204>
	s_wait_storecnt 0x0                                        // 000000001B38: BFC10000
	global_inv scope:SCOPE_DEV                                 // 000000001B3C: EE0AC07C 00080000 00000000
	s_wait_loadcnt 0x0                                         // 000000001B48: BFC00000
	s_or_b32 exec_lo, exec_lo, s9                              // 000000001B4C: 8C7E097E
	s_delay_alu instid0(SALU_CYCLE_1) | instskip(SKIP_2) | instid1(VALU_DEP_1)// 000000001B50: BF8700B9
	v_mbcnt_lo_u32_b32 v0, exec_lo, 0                          // 000000001B54: D71F0000 0001007E
	s_barrier_signal -1                                        // 000000001B5C: BE804EC1
	s_barrier_wait 0xffff                                      // 000000001B60: BF94FFFF
	v_cmp_eq_u32_e32 vcc_lo, 0, v0                             // 000000001B64: 7C940080
	s_and_saveexec_b32 s2, vcc_lo                              // 000000001B68: BE82206A
	s_cbranch_execz 5                                          // 000000001B6C: BFA50005 <grid_total+0x284>
	v_mov_b32_e32 v0, 0                                        // 000000001B70: 7E000280
	s_wait_kmcnt 0x0                                           // 000000001B74: BFC70000
	global_load_b32 v0, v0, s[4:5] scope:SCOPE_DEV             // 000000001B78: EE050004 00080000 00000000
	s_wait_xcnt 0x0                                            // 000000001B84: BFC50000
	s_or_b32 exec_lo, exec_lo, s2                              // 000000001B88: 8C7E027E
	s_load_b32 s0, s[0:1], 0xc                                 // 000000001B8C: F4000000 F800000C
	s_wait_kmcnt 0x0                                           // 000000001B94: BFC70000
	s_and_b32 s0, s0, 0xffff                                   // 000000001B98: 8B00FF00 0000FFFF
	s_delay_alu instid0(SALU_CYCLE_1) | instskip(SKIP_2) | instid1(VALU_DEP_1)// 000000001BA0: BF8700B9
	v_mad_u32 v1, s8, s0, v1                                   // 000000001BA4: D6350001 04040008
	s_wait_loadcnt 0x0                                         // 000000001BAC: BFC00000
	v_readfirstlane_b32 s0, v0                                 // 000000001BB0: 7E000500
	v_mov_b32_e32 v0, s0                                       // 000000001BB4: 7E000200
	global_store_b32 v1, v0, s[6:7] scale_offset               // 000000001BB8: EE068006 00010000 00000001
	s_endpgm                                                   // 000000001BC4: BFB00000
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
	s_code_end                                                 // 000000001C00: BF9F0000
	s_code_end                                                 // 000000001C04: BF9F0000
	s_code_end                                                 // 000000001C08: BF9F0000
	s_code_end                                                 // 000000001C0C: BF9F0000
	s_code_end                                                 // 000000001C10: BF9F0000
	s_code_end                                                 // 000000001C14: BF9F0000
	s_code_end                                                 // 000000001C18: BF9F0000
	s_code_end                                                 // 000000001C1C: BF9F0000
	s_code_end                                                 // 000000001C20: BF9F0000
	s_code_end                                                 // 000000001C24: BF9F0000
	s_code_end                                                 // 000000001C28: BF9F0000
	s_code_end                                                 // 000000001C2C: BF9F0000
	s_code_end                                                 // 000000001C30: BF9F0000
	s_code_end                                                 // 000000001C34: BF9F0000
	s_code_end                                                 // 000000001C38: BF9F0000
	s_code_end                                                 // 000000001C3C: BF9F0000
	s_code_end                                                 // 000000001C40: BF9F0000
	s_code_end                                                 // 000000001C44: BF9F0000
	s_code_end                                                 // 000000001C48: BF9F0000
	s_code_end                                                 // 000000001C4C: BF9F0000
	s_code_end                                                 // 000000001C50: BF9F0000
	s_code_end                                                 // 000000001C54: BF9F0000
	s_code_end                                                 // 000000001C58: BF9F0000
	s_code_end                                                 // 000000001C5C: BF9F0000
	s_code_end                                                 // 000000001C60: BF9F0000
	s_code_end                                                 // 000000001C64: BF9F0000
	s_code_end                                                 // 000000001C68: BF9F0000
	s_code_end                                                 // 000000001C6C: BF9F0000
	s_code_end                                                 // 000000001C70: BF9F0000
	s_code_end                                                 // 000000001C74: BF9F0000
	s_code_end                                                 // 000000001C78: BF9F0000
	s_code_end                                                 // 000000001C7C: BF9F0000
	s_code_end                                                 // 000000001C80: BF9F0000
	s_code_end                                                 // 000000001C84: BF9F0000
	s_code_end                                                 // 000000001C88: BF9F0000
	s_code_end                                                 // 000000001C8C: BF9F0000
	s_code_end                                                 // 000000001C90: BF9F0000
	s_code_end                                                 // 000000001C94: BF9F0000
	s_code_end                                                 // 000000001C98: BF9F0000
	s_code_end                                                 // 000000001C9C: BF9F0000
	s_code_end                                                 // 000000001CA0: BF9F0000
	s_code_end                                                 // 000000001CA4: BF9F0000
	s_code_end                                                 // 000000001CA8: BF9F0000
	s_code_end                                                 // 000000001CAC: BF9F0000
	s_code_end                                                 // 000000001CB0: BF9F0000
	s_code_end                                                 // 000000001CB4: BF9F0000
	s_code_end                                                 // 000000001CB8: BF9F0000
	s_code_end                                                 // 000000001CBC: BF9F0000
	s_code_end                                                 // 000000001CC0: BF9F0000
	s_code_end                                                 // 000000001CC4: BF9F0000
	s_code_end                                                 // 000000001CC8: BF9F0000
	s_code_end                                                 // 000000001CCC: BF9F0000
	s_code_end                                                 // 000000001CD0: BF9F0000
	s_code_end                                                 // 000000001CD4: BF9F0000
	s_code_end                                                 // 000000001CD8: BF9F0000
	s_code_end                                                 // 000000001CDC: BF9F0000
	s_code_end                                                 // 000000001CE0: BF9F0000
	s_code_end                                                 // 000000001CE4: BF9F0000
	s_code_end                                                 // 000000001CE8: BF9F0000
	s_code_end                                                 // 000000001CEC: BF9F0000
	s_code_end                                                 // 000000001CF0: BF9F0000
	s_code_end                                                 // 000000001CF4: BF9F0000
	s_code_end                                                 // 000000001CF8: BF9F0000
	s_code_end                                                 // 000000001CFC: BF9F0000
	s_code_end                                                 // 000000001D00: BF9F0000
	s_code_end                                                 // 000000001D04: BF9F0000
	s_code_end                                                 // 000000001D08: BF9F0000
	s_code_end                                                 // 000000001D0C: BF9F0000
	s_code_end                                                 // 000000001D10: BF9F0000
	s_code_end                                                 // 000000001D14: BF9F0000
	s_code_end                                                 // 000000001D18: BF9F0000
	s_code_end                                                 // 000000001D1C: BF9F0000
	s_code_end                                                 // 000000001D20: BF9F0000
	s_code_end                                                 // 000000001D24: BF9F0000
	s_code_end                                                 // 000000001D28: BF9F0000
	s_code_end                                                 // 000000001D2C: BF9F0000
	s_code_end                                                 // 000000001D30: BF9F0000
	s_code_end                                                 // 000000001D34: BF9F0000
	s_code_end                                                 // 000000001D38: BF9F0000
	s_code_end                                                 // 000000001D3C: BF9F0000
	s_code_end                                                 // 000000001D40: BF9F0000
	s_code_end                                                 // 000000001D44: BF9F0000
	s_code_end                                                 // 000000001D48: BF9F0000
	s_code_end                                                 // 000000001D4C: BF9F0000
	s_code_end                                                 // 000000001D50: BF9F0000
	s_code_end                                                 // 000000001D54: BF9F0000
	s_code_end                                                 // 000000001D58: BF9F0000
	s_code_end                                                 // 000000001D5C: BF9F0000
	s_code_end                                                 // 000000001D60: BF9F0000
	s_code_end                                                 // 000000001D64: BF9F0000
	s_code_end                                                 // 000000001D68: BF9F0000
	s_code_end                                                 // 000000001D6C: BF9F0000
	s_code_end                                                 // 000000001D70: BF9F0000
	s_code_end                                                 // 000000001D74: BF9F0000
	s_code_end                                                 // 000000001D78: BF9F0000
	s_code_end                                                 // 000000001D7C: BF9F0000
