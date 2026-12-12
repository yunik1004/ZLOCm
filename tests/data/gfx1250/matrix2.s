
/data/gfx1250/matrix2.co:	file format elf64-amdgpu

Disassembly of section .text:

0000000000009800 <wmma_i32_16x16x16_iu4_uu>:
	s_load_b128 s[4:7], s[0:1], 0x0                            // 000000009800: F4004100 F8000000
	v_dual_mov_b32 v3, 0 :: v_dual_lshlrev_b32 v2, 2, v0       // 000000009808: CA220080 03020082
	s_wait_xcnt 0x0                                            // 000000009810: BFC50000
	s_load_b64 s[0:1], s[0:1], 0x10                            // 000000009814: F4002000 F8000010
	s_wait_kmcnt 0x0                                           // 00000000981C: BFC70000
	s_delay_alu instid0(VALU_DEP_1) | instskip(NEXT) | instid1(VALU_DEP_1)// 000000009820: BF870091
	v_add_nc_u64_e32 v[2:3], s[6:7], v[2:3]                    // 000000009824: 50040406
	v_mad_co_u64_u32 v[10:11], null, v0, 28, v[2:3]            // 000000009828: D6FE7C0A 04093900
	s_clause 0x1                                               // 000000009830: BF850001
	global_load_b32 v1, v0, s[6:7] scale_offset                // 000000009834: EE050006 00010001 00000000
	global_load_b32 v18, v0, s[0:1] scale_offset               // 000000009840: EE050000 00010012 00000000
	s_clause 0x1                                               // 00000000984C: BF850001
	global_load_b128 v[6:9], v[10:11], off offset:144          // 000000009850: EE05C07C 00000006 0000900A
	global_load_b128 v[2:5], v[10:11], off offset:128          // 00000000985C: EE05C07C 00000002 0000800A
	s_wait_xcnt 0x2                                            // 000000009868: BFC50002
	v_lshlrev_b32_e32 v0, 5, v0                                // 00000000986C: 30000085
	s_wait_loadcnt 0x0                                         // 000000009870: BFC00000
	v_wmma_i32_16x16x16_iu4 v[10:17], v1, v18, v[2:9]          // 000000009874: CC45400A 1C0A2501
	s_clause 0x1                                               // 00000000987C: BF850001
	global_store_b128 v0, v[14:17], s[4:5] offset:16           // 000000009880: EE074004 07000000 00001000
	global_store_b128 v0, v[10:13], s[4:5]                     // 00000000988C: EE074004 05000000 00000000
	s_endpgm                                                   // 000000009898: BFB00000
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

0000000000009900 <wmma_i32_16x16x16_iu4_su>:
	s_load_b128 s[4:7], s[0:1], 0x0                            // 000000009900: F4004100 F8000000
	v_dual_mov_b32 v3, 0 :: v_dual_lshlrev_b32 v2, 2, v0       // 000000009908: CA220080 03020082
	s_wait_xcnt 0x0                                            // 000000009910: BFC50000
	s_load_b64 s[0:1], s[0:1], 0x10                            // 000000009914: F4002000 F8000010
	s_wait_kmcnt 0x0                                           // 00000000991C: BFC70000
	s_delay_alu instid0(VALU_DEP_1) | instskip(NEXT) | instid1(VALU_DEP_1)// 000000009920: BF870091
	v_add_nc_u64_e32 v[2:3], s[6:7], v[2:3]                    // 000000009924: 50040406
	v_mad_co_u64_u32 v[12:13], null, v0, 28, v[2:3]            // 000000009928: D6FE7C0C 04093900
	s_clause 0x1                                               // 000000009930: BF850001
	global_load_b32 v1, v0, s[6:7] scale_offset                // 000000009934: EE050006 00010001 00000000
	global_load_b32 v2, v0, s[0:1] scale_offset                // 000000009940: EE050000 00010002 00000000
	s_clause 0x1                                               // 00000000994C: BF850001
	global_load_b128 v[8:11], v[12:13], off offset:144         // 000000009950: EE05C07C 00000008 0000900C
	global_load_b128 v[4:7], v[12:13], off offset:128          // 00000000995C: EE05C07C 00000004 0000800C
	s_wait_loadcnt 0x3                                         // 000000009968: BFC00003
	s_wait_xcnt 0x2                                            // 00000000996C: BFC50002
	v_dual_mov_b32 v0, v1 :: v_dual_lshlrev_b32 v3, 5, v0      // 000000009970: CA220101 00020085
	s_wait_loadcnt 0x0                                         // 000000009978: BFC00000
	v_wmma_i32_16x16x16_iu4 v[4:11], v0, v2, v[4:11] neg_lo:[1,0,0]// 00000000997C: CC454004 3C120500
	s_clause 0x1                                               // 000000009984: BF850001
	global_store_b128 v3, v[8:11], s[4:5] offset:16            // 000000009988: EE074004 04000000 00001003
	global_store_b128 v3, v[4:7], s[4:5]                       // 000000009994: EE074004 02000000 00000003
	s_endpgm                                                   // 0000000099A0: BFB00000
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

0000000000009a00 <wmma_i32_16x16x32_iu4_us>:
	s_load_b128 s[4:7], s[0:1], 0x0                            // 000000009A00: F4004100 F8000000
	v_dual_mov_b32 v12, v0 :: v_dual_mov_b32 v1, 0             // 000000009A08: CA100100 0C000080
	s_wait_xcnt 0x0                                            // 000000009A10: BFC50000
	s_load_b64 s[0:1], s[0:1], 0x10                            // 000000009A14: F4002000 F8000010
	s_delay_alu instid0(VALU_DEP_1) | instskip(SKIP_1) | instid1(VALU_DEP_1)// 000000009A1C: BF8700A1
	v_lshlrev_b32_e32 v0, 3, v12                               // 000000009A20: 30001883
	s_wait_kmcnt 0x0                                           // 000000009A24: BFC70000
	v_add_nc_u64_e32 v[0:1], s[6:7], v[0:1]                    // 000000009A28: 50000006
	s_delay_alu instid0(VALU_DEP_1)                            // 000000009A2C: BF870001
	v_mad_co_u64_u32 v[14:15], null, v12, 24, v[0:1]           // 000000009A30: D6FE7C0E 0401310C
	s_clause 0x1                                               // 000000009A38: BF850001
	global_load_b64 v[0:1], v12, s[6:7] scale_offset           // 000000009A3C: EE054006 00010000 0000000C
	global_load_b64 v[2:3], v12, s[0:1] scale_offset           // 000000009A48: EE054000 00010002 0000000C
	s_clause 0x1                                               // 000000009A54: BF850001
	global_load_b128 v[8:11], v[14:15], off offset:272         // 000000009A58: EE05C07C 00000008 0001100E
	global_load_b128 v[4:7], v[14:15], off offset:256          // 000000009A64: EE05C07C 00000004 0001000E
	s_wait_xcnt 0x2                                            // 000000009A70: BFC50002
	v_lshlrev_b32_e32 v12, 5, v12                              // 000000009A74: 30181885
	s_wait_loadcnt 0x0                                         // 000000009A78: BFC00000
	v_wmma_i32_16x16x32_iu4 v[4:11], v[0:1], v[2:3], v[4:11] neg_lo:[0,1,0]// 000000009A7C: CC4A4004 5C120500
	s_clause 0x1                                               // 000000009A84: BF850001
	global_store_b128 v12, v[8:11], s[4:5] offset:16           // 000000009A88: EE074004 04000000 0000100C
	global_store_b128 v12, v[4:7], s[4:5]                      // 000000009A94: EE074004 02000000 0000000C
	s_endpgm                                                   // 000000009AA0: BFB00000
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

0000000000009b00 <wmma_i32_16x16x32_iu4_ss>:
	s_load_b128 s[4:7], s[0:1], 0x0                            // 000000009B00: F4004100 F8000000
	v_dual_mov_b32 v12, v0 :: v_dual_mov_b32 v1, 0             // 000000009B08: CA100100 0C000080
	s_wait_xcnt 0x0                                            // 000000009B10: BFC50000
	s_load_b64 s[0:1], s[0:1], 0x10                            // 000000009B14: F4002000 F8000010
	s_delay_alu instid0(VALU_DEP_1) | instskip(SKIP_1) | instid1(VALU_DEP_1)// 000000009B1C: BF8700A1
	v_lshlrev_b32_e32 v0, 3, v12                               // 000000009B20: 30001883
	s_wait_kmcnt 0x0                                           // 000000009B24: BFC70000
	v_add_nc_u64_e32 v[0:1], s[6:7], v[0:1]                    // 000000009B28: 50000006
	s_delay_alu instid0(VALU_DEP_1)                            // 000000009B2C: BF870001
	v_mad_co_u64_u32 v[14:15], null, v12, 24, v[0:1]           // 000000009B30: D6FE7C0E 0401310C
	s_clause 0x1                                               // 000000009B38: BF850001
	global_load_b64 v[0:1], v12, s[6:7] scale_offset           // 000000009B3C: EE054006 00010000 0000000C
	global_load_b64 v[2:3], v12, s[0:1] scale_offset           // 000000009B48: EE054000 00010002 0000000C
	s_clause 0x1                                               // 000000009B54: BF850001
	global_load_b128 v[8:11], v[14:15], off offset:272         // 000000009B58: EE05C07C 00000008 0001100E
	global_load_b128 v[4:7], v[14:15], off offset:256          // 000000009B64: EE05C07C 00000004 0001000E
	s_wait_xcnt 0x2                                            // 000000009B70: BFC50002
	v_lshlrev_b32_e32 v12, 5, v12                              // 000000009B74: 30181885
	s_wait_loadcnt 0x0                                         // 000000009B78: BFC00000
	v_wmma_i32_16x16x32_iu4 v[4:11], v[0:1], v[2:3], v[4:11] neg_lo:[1,1,0]// 000000009B7C: CC4A4004 7C120500
	s_clause 0x1                                               // 000000009B84: BF850001
	global_store_b128 v12, v[8:11], s[4:5] offset:16           // 000000009B88: EE074004 04000000 0000100C
	global_store_b128 v12, v[4:7], s[4:5]                      // 000000009B94: EE074004 02000000 0000000C
	s_endpgm                                                   // 000000009BA0: BFB00000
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

0000000000009c00 <wmma_i32_16x16x16_iu8_ss_clamp>:
	s_load_b128 s[4:7], s[0:1], 0x0                            // 000000009C00: F4004100 F8000000
	v_dual_mov_b32 v3, 0 :: v_dual_lshlrev_b32 v2, 3, v0       // 000000009C08: CA220080 03020083
	s_wait_xcnt 0x0                                            // 000000009C10: BFC50000
	s_load_b64 s[0:1], s[0:1], 0x10                            // 000000009C14: F4002000 F8000010
	s_wait_kmcnt 0x0                                           // 000000009C1C: BFC70000
	s_delay_alu instid0(VALU_DEP_1) | instskip(NEXT) | instid1(VALU_DEP_1)// 000000009C20: BF870091
	v_add_nc_u64_e32 v[2:3], s[6:7], v[2:3]                    // 000000009C24: 50040406
	v_mad_co_u64_u32 v[10:11], null, v0, 24, v[2:3]            // 000000009C28: D6FE7C0A 04093100
	s_clause 0x1                                               // 000000009C30: BF850001
	global_load_b64 v[18:19], v0, s[6:7] scale_offset          // 000000009C34: EE054006 00010012 00000000
	global_load_b64 v[20:21], v0, s[0:1] scale_offset          // 000000009C40: EE054000 00010014 00000000
	s_clause 0x1                                               // 000000009C4C: BF850001
	global_load_b128 v[6:9], v[10:11], off offset:272          // 000000009C50: EE05C07C 00000006 0001100A
	global_load_b128 v[2:5], v[10:11], off offset:256          // 000000009C5C: EE05C07C 00000002 0001000A
	s_wait_xcnt 0x2                                            // 000000009C68: BFC50002
	v_lshlrev_b32_e32 v0, 5, v0                                // 000000009C6C: 30000085
	s_wait_loadcnt 0x0                                         // 000000009C70: BFC00000
	v_wmma_i32_16x16x16_iu8 v[10:17], v[18:19], v[20:21], v[2:9] neg_lo:[1,1,0] clamp// 000000009C74: CC44C00A 7C0A2912
	s_clause 0x1                                               // 000000009C7C: BF850001
	global_store_b128 v0, v[14:17], s[4:5] offset:16           // 000000009C80: EE074004 07000000 00001000
	global_store_b128 v0, v[10:13], s[4:5]                     // 000000009C8C: EE074004 05000000 00000000
	s_endpgm                                                   // 000000009C98: BFB00000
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

0000000000009d00 <wmma_i32_16x16x16_iu4_uu_clamp>:
	s_load_b128 s[4:7], s[0:1], 0x0                            // 000000009D00: F4004100 F8000000
	v_dual_mov_b32 v3, 0 :: v_dual_lshlrev_b32 v2, 2, v0       // 000000009D08: CA220080 03020082
	s_wait_xcnt 0x0                                            // 000000009D10: BFC50000
	s_load_b64 s[0:1], s[0:1], 0x10                            // 000000009D14: F4002000 F8000010
	s_wait_kmcnt 0x0                                           // 000000009D1C: BFC70000
	s_delay_alu instid0(VALU_DEP_1) | instskip(NEXT) | instid1(VALU_DEP_1)// 000000009D20: BF870091
	v_add_nc_u64_e32 v[2:3], s[6:7], v[2:3]                    // 000000009D24: 50040406
	v_mad_co_u64_u32 v[10:11], null, v0, 28, v[2:3]            // 000000009D28: D6FE7C0A 04093900
	s_clause 0x1                                               // 000000009D30: BF850001
	global_load_b32 v1, v0, s[6:7] scale_offset                // 000000009D34: EE050006 00010001 00000000
	global_load_b32 v18, v0, s[0:1] scale_offset               // 000000009D40: EE050000 00010012 00000000
	s_clause 0x1                                               // 000000009D4C: BF850001
	global_load_b128 v[6:9], v[10:11], off offset:144          // 000000009D50: EE05C07C 00000006 0000900A
	global_load_b128 v[2:5], v[10:11], off offset:128          // 000000009D5C: EE05C07C 00000002 0000800A
	s_wait_xcnt 0x2                                            // 000000009D68: BFC50002
	v_lshlrev_b32_e32 v0, 5, v0                                // 000000009D6C: 30000085
	s_wait_loadcnt 0x0                                         // 000000009D70: BFC00000
	v_wmma_i32_16x16x16_iu4 v[10:17], v1, v18, v[2:9] clamp    // 000000009D74: CC45C00A 1C0A2501
	s_clause 0x1                                               // 000000009D7C: BF850001
	global_store_b128 v0, v[14:17], s[4:5] offset:16           // 000000009D80: EE074004 07000000 00001000
	global_store_b128 v0, v[10:13], s[4:5]                     // 000000009D8C: EE074004 05000000 00000000
	s_endpgm                                                   // 000000009D98: BFB00000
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

0000000000009e00 <wmma_i32_16x16x32_iu4_ss_clamp>:
	s_load_b128 s[4:7], s[0:1], 0x0                            // 000000009E00: F4004100 F8000000
	v_dual_mov_b32 v12, v0 :: v_dual_mov_b32 v1, 0             // 000000009E08: CA100100 0C000080
	s_wait_xcnt 0x0                                            // 000000009E10: BFC50000
	s_load_b64 s[0:1], s[0:1], 0x10                            // 000000009E14: F4002000 F8000010
	s_delay_alu instid0(VALU_DEP_1) | instskip(SKIP_1) | instid1(VALU_DEP_1)// 000000009E1C: BF8700A1
	v_lshlrev_b32_e32 v0, 3, v12                               // 000000009E20: 30001883
	s_wait_kmcnt 0x0                                           // 000000009E24: BFC70000
	v_add_nc_u64_e32 v[0:1], s[6:7], v[0:1]                    // 000000009E28: 50000006
	s_delay_alu instid0(VALU_DEP_1)                            // 000000009E2C: BF870001
	v_mad_co_u64_u32 v[14:15], null, v12, 24, v[0:1]           // 000000009E30: D6FE7C0E 0401310C
	s_clause 0x1                                               // 000000009E38: BF850001
	global_load_b64 v[0:1], v12, s[6:7] scale_offset           // 000000009E3C: EE054006 00010000 0000000C
	global_load_b64 v[2:3], v12, s[0:1] scale_offset           // 000000009E48: EE054000 00010002 0000000C
	s_clause 0x1                                               // 000000009E54: BF850001
	global_load_b128 v[8:11], v[14:15], off offset:272         // 000000009E58: EE05C07C 00000008 0001100E
	global_load_b128 v[4:7], v[14:15], off offset:256          // 000000009E64: EE05C07C 00000004 0001000E
	s_wait_xcnt 0x2                                            // 000000009E70: BFC50002
	v_lshlrev_b32_e32 v12, 5, v12                              // 000000009E74: 30181885
	s_wait_loadcnt 0x0                                         // 000000009E78: BFC00000
	v_wmma_i32_16x16x32_iu4 v[4:11], v[0:1], v[2:3], v[4:11] neg_lo:[1,1,0] clamp// 000000009E7C: CC4AC004 7C120500
	s_clause 0x1                                               // 000000009E84: BF850001
	global_store_b128 v12, v[8:11], s[4:5] offset:16           // 000000009E88: EE074004 04000000 0000100C
	global_store_b128 v12, v[4:7], s[4:5]                      // 000000009E94: EE074004 02000000 0000000C
	s_endpgm                                                   // 000000009EA0: BFB00000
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

0000000000009f00 <swmmac_i32_16x16x64_iu4_k0_ss_clamp>:
	s_clause 0x1                                               // 000000009F00: BF850001
	s_load_b128 s[4:7], s[0:1], 0x0                            // 000000009F04: F4004100 F8000000
	s_load_b64 s[2:3], s[0:1], 0x10                            // 000000009F0C: F4002080 F8000010
	v_dual_mov_b32 v3, 0 :: v_dual_lshlrev_b32 v2, 3, v0       // 000000009F14: CA220080 03020083
	v_mul_hi_i32_i24_e32 v7, -12, v0                           // 000000009F1C: 140E00CC
	v_mul_i32_i24_e32 v6, -12, v0                              // 000000009F20: 120C00CC
	s_wait_kmcnt 0x0                                           // 000000009F24: BFC70000
	s_delay_alu instid0(VALU_DEP_3) | instskip(SKIP_1) | instid1(VALU_DEP_1)// 000000009F28: BF8700A3
	v_add_nc_u64_e32 v[4:5], s[6:7], v[2:3]                    // 000000009F2C: 50080406
	v_lshlrev_b32_e32 v2, 4, v0                                // 000000009F30: 30040084
	v_add_nc_u64_e32 v[2:3], s[2:3], v[2:3]                    // 000000009F34: 50040402
	s_delay_alu instid0(VALU_DEP_3) | instskip(NEXT) | instid1(VALU_DEP_2)// 000000009F38: BF870113
	v_mad_co_u64_u32 v[14:15], null, v0, 24, v[4:5]            // 000000009F3C: D6FE7C0E 04113100
	v_add_nc_u64_e32 v[16:17], v[2:3], v[6:7]                  // 000000009F44: 50200D02
	s_clause 0x1                                               // 000000009F48: BF850001
	global_load_b64 v[18:19], v0, s[6:7] scale_offset          // 000000009F4C: EE054006 00010012 00000000
	global_load_b128 v[10:13], v0, s[2:3] scale_offset         // 000000009F58: EE05C002 0001000A 00000000
	s_clause 0x1                                               // 000000009F64: BF850001
	global_load_b128 v[6:9], v[14:15], off offset:272          // 000000009F68: EE05C07C 00000006 0001100E
	global_load_b128 v[2:5], v[14:15], off offset:256          // 000000009F74: EE05C07C 00000002 0001000E
	global_load_b32 v1, v[16:17], off offset:512               // 000000009F80: EE05007C 00000001 00020010
	s_wait_xcnt 0x3                                            // 000000009F8C: BFC50003
	v_lshlrev_b32_e32 v0, 5, v0                                // 000000009F90: 30000085
	s_wait_loadcnt 0x0                                         // 000000009F94: BFC00000
	v_swmmac_i32_16x16x64_iu4 v[2:9], v[18:19], v[10:13], v1 neg_lo:[1,1,0] clamp// 000000009F98: CC56C002 7C061512
	s_clause 0x1                                               // 000000009FA0: BF850001
	global_store_b128 v0, v[6:9], s[4:5] offset:16             // 000000009FA4: EE074004 03000000 00001000
	global_store_b128 v0, v[2:5], s[4:5]                       // 000000009FB0: EE074004 01000000 00000000
	s_endpgm                                                   // 000000009FBC: BFB00000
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

000000000000a000 <swmmac_i32_16x16x32_iu8_k1_su_clamp>:
	s_clause 0x1                                               // 00000000A000: BF850001
	s_load_b128 s[4:7], s[0:1], 0x0                            // 00000000A004: F4004100 F8000000
	s_load_b64 s[2:3], s[0:1], 0x10                            // 00000000A00C: F4002080 F8000010
	v_dual_mov_b32 v3, 0 :: v_dual_lshlrev_b32 v2, 3, v0       // 00000000A014: CA220080 03020083
	v_mul_hi_i32_i24_e32 v7, -12, v0                           // 00000000A01C: 140E00CC
	v_mul_i32_i24_e32 v6, -12, v0                              // 00000000A020: 120C00CC
	s_wait_kmcnt 0x0                                           // 00000000A024: BFC70000
	s_delay_alu instid0(VALU_DEP_3) | instskip(SKIP_1) | instid1(VALU_DEP_1)// 00000000A028: BF8700A3
	v_add_nc_u64_e32 v[4:5], s[6:7], v[2:3]                    // 00000000A02C: 50080406
	v_lshlrev_b32_e32 v2, 4, v0                                // 00000000A030: 30040084
	v_add_nc_u64_e32 v[2:3], s[2:3], v[2:3]                    // 00000000A034: 50040402
	s_delay_alu instid0(VALU_DEP_3) | instskip(NEXT) | instid1(VALU_DEP_2)// 00000000A038: BF870113
	v_mad_co_u64_u32 v[14:15], null, v0, 24, v[4:5]            // 00000000A03C: D6FE7C0E 04113100
	v_add_nc_u64_e32 v[16:17], v[2:3], v[6:7]                  // 00000000A044: 50200D02
	s_clause 0x1                                               // 00000000A048: BF850001
	global_load_b64 v[18:19], v0, s[6:7] scale_offset          // 00000000A04C: EE054006 00010012 00000000
	global_load_b128 v[10:13], v0, s[2:3] scale_offset         // 00000000A058: EE05C002 0001000A 00000000
	s_clause 0x1                                               // 00000000A064: BF850001
	global_load_b128 v[6:9], v[14:15], off offset:272          // 00000000A068: EE05C07C 00000006 0001100E
	global_load_b128 v[2:5], v[14:15], off offset:256          // 00000000A074: EE05C07C 00000002 0001000E
	global_load_b32 v1, v[16:17], off offset:512               // 00000000A080: EE05007C 00000001 00020010
	s_wait_xcnt 0x3                                            // 00000000A08C: BFC50003
	v_lshlrev_b32_e32 v0, 5, v0                                // 00000000A090: 30000085
	s_wait_loadcnt 0x0                                         // 00000000A094: BFC00000
	v_swmmac_i32_16x16x32_iu8 v[2:9], v[18:19], v[10:13], v1 index_key:1 neg_lo:[1,0,0] clamp// 00000000A098: CC54C802 3C061512
	s_clause 0x1                                               // 00000000A0A0: BF850001
	global_store_b128 v0, v[6:9], s[4:5] offset:16             // 00000000A0A4: EE074004 03000000 00001000
	global_store_b128 v0, v[2:5], s[4:5]                       // 00000000A0B0: EE074004 01000000 00000000
	s_endpgm                                                   // 00000000A0BC: BFB00000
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

000000000000a100 <swmmac_f32_16x16x32_f16_k0_negh>:
	s_clause 0x1                                               // 00000000A100: BF850001
	s_load_b128 s[4:7], s[0:1], 0x0                            // 00000000A104: F4004100 F8000000
	s_load_b64 s[2:3], s[0:1], 0x10                            // 00000000A10C: F4002080 F8000010
	v_dual_mov_b32 v23, 0 :: v_dual_lshlrev_b32 v22, 4, v0     // 00000000A114: CA220080 17160084
	v_mul_hi_i32_i24_e32 v5, 0xffffffe4, v0                    // 00000000A11C: 140A00FF FFFFFFE4
	v_mul_i32_i24_e32 v4, 0xffffffe4, v0                       // 00000000A124: 120800FF FFFFFFE4
	s_wait_kmcnt 0x0                                           // 00000000A12C: BFC70000
	s_delay_alu instid0(VALU_DEP_3) | instskip(NEXT) | instid1(VALU_DEP_1)// 00000000A130: BF870093
	v_add_nc_u64_e32 v[2:3], s[6:7], v[22:23]                  // 00000000A134: 50042C06
	v_add_nc_u64_e32 v[24:25], v[2:3], v[22:23]                // 00000000A138: 50302D02
	v_lshlrev_b32_e32 v22, 5, v0                               // 00000000A13C: 302C0085
	s_delay_alu instid0(VALU_DEP_1) | instskip(NEXT) | instid1(VALU_DEP_1)// 00000000A140: BF870091
	v_add_nc_u64_e32 v[2:3], s[2:3], v[22:23]                  // 00000000A144: 50042C02
	v_add_nc_u64_e32 v[26:27], v[2:3], v[4:5]                  // 00000000A148: 50340902
	global_load_b128 v[18:21], v0, s[6:7] scale_offset         // 00000000A14C: EE05C006 00010012 00000000
	global_load_b128 v[6:9], v22, s[2:3] offset:16             // 00000000A158: EE05C002 00000006 00001016
	s_clause 0x1                                               // 00000000A164: BF850001
	global_load_b128 v[14:17], v[24:25], off offset:528        // 00000000A168: EE05C07C 0000000E 00021018
	global_load_b128 v[10:13], v[24:25], off offset:512        // 00000000A174: EE05C07C 0000000A 00020018
	s_clause 0x1                                               // 00000000A180: BF850001
	global_load_b128 v[2:5], v22, s[2:3]                       // 00000000A184: EE05C002 00000002 00000016
	global_load_b32 v1, v[26:27], off offset:1024              // 00000000A190: EE05007C 00000001 0004001A
	s_wait_loadcnt 0x0                                         // 00000000A19C: BFC00000
	v_swmmac_f32_16x16x32_f16 v[10:17], v[18:21], v[2:9], v1 neg_hi:[1,0,0]// 00000000A1A0: CC50410A 1C060512
	s_clause 0x1                                               // 00000000A1A8: BF850001
	global_store_b128 v22, v[14:17], s[4:5] offset:16          // 00000000A1AC: EE074004 07000000 00001016
	global_store_b128 v22, v[10:13], s[4:5]                    // 00000000A1B8: EE074004 05000000 00000016
	s_endpgm                                                   // 00000000A1C4: BFB00000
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

000000000000a200 <swmmac_f16_16x16x32_f16_k1_negl>:
	s_clause 0x1                                               // 00000000A200: BF850001
	s_load_b64 s[2:3], s[0:1], 0x10                            // 00000000A204: F4002080 F8000010
	s_load_b128 s[4:7], s[0:1], 0x0                            // 00000000A20C: F4004100 F8000000
	v_dual_mov_b32 v19, 0 :: v_dual_lshlrev_b32 v18, 5, v0     // 00000000A214: CA220080 13120085
	v_mul_hi_i32_i24_e32 v5, 0xffffffe4, v0                    // 00000000A21C: 140A00FF FFFFFFE4
	v_mul_i32_i24_e32 v4, 0xffffffe4, v0                       // 00000000A224: 120800FF FFFFFFE4
	s_wait_kmcnt 0x0                                           // 00000000A22C: BFC70000
	s_delay_alu instid0(VALU_DEP_3) | instskip(NEXT) | instid1(VALU_DEP_1)// 00000000A230: BF870093
	v_add_nc_u64_e32 v[2:3], s[2:3], v[18:19]                  // 00000000A234: 50042402
	v_add_nc_u64_e32 v[20:21], v[2:3], v[4:5]                  // 00000000A238: 50280902
	s_clause 0x1                                               // 00000000A23C: BF850001
	global_load_b128 v[10:13], v0, s[6:7] scale_offset         // 00000000A240: EE05C006 0001000A 00000000
	global_load_b128 v[14:17], v0, s[6:7] offset:512 scale_offset// 00000000A24C: EE05C006 0001000E 00020000
	s_clause 0x2                                               // 00000000A258: BF850002
	global_load_b128 v[6:9], v18, s[2:3] offset:16             // 00000000A25C: EE05C002 00000006 00001012
	global_load_b128 v[2:5], v18, s[2:3]                       // 00000000A268: EE05C002 00000002 00000012
	global_load_b32 v1, v[20:21], off offset:1024              // 00000000A274: EE05007C 00000001 00040014
	s_wait_loadcnt 0x0                                         // 00000000A280: BFC00000
	v_swmmac_f16_16x16x32_f16 v[14:17], v[10:13], v[2:9], v1 index_key:1 neg_lo:[1,0,0]// 00000000A284: CC52480E 3C06050A
	global_store_b128 v0, v[14:17], s[4:5] scale_offset        // 00000000A28C: EE074004 07010000 00000000
	s_endpgm                                                   // 00000000A298: BFB00000
	s_nop 0                                                    // 00000000A29C: BF800000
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

000000000000a300 <wmma_f32_16x16x32_f16_null>:
	s_load_b128 s[4:7], s[0:1], 0x0                            // 00000000A300: F4004100 F8000000
	v_dual_mov_b32 v3, 0 :: v_dual_lshlrev_b32 v2, 2, v0       // 00000000A308: CA220080 03020082
	s_wait_xcnt 0x0                                            // 00000000A310: BFC50000
	s_load_b64 s[0:1], s[0:1], 0x10                            // 00000000A314: F4002000 F8000010
	v_lshlrev_b32_e32 v4, 5, v0                                // 00000000A31C: 30080085
	s_wait_kmcnt 0x0                                           // 00000000A320: BFC70000
	v_add_nc_u64_e32 v[2:3], s[6:7], v[2:3]                    // 00000000A324: 50040406
	s_delay_alu instid0(VALU_DEP_1)                            // 00000000A328: BF870001
	v_mad_co_u64_u32 v[2:3], null, v0, 28, v[2:3]              // 00000000A32C: D6FE7C02 04093900
	global_load_b32 v1, v0, s[6:7] scale_offset                // 00000000A334: EE050006 00010001 00000000
	s_clause 0x1                                               // 00000000A340: BF850001
	global_load_b128 v[20:23], v4, s[0:1] offset:16            // 00000000A344: EE05C000 00000014 00001004
	global_load_b128 v[16:19], v4, s[0:1]                      // 00000000A350: EE05C000 00000010 00000004
	s_clause 0x1                                               // 00000000A35C: BF850001
	global_load_b128 v[36:39], v[2:3], off offset:144          // 00000000A360: EE05C07C 00000024 00009002
	global_load_b128 v[32:35], v[2:3], off offset:128          // 00000000A36C: EE05C07C 00000020 00008002
	s_wait_loadcnt 0x4                                         // 00000000A378: BFC00004
	s_wait_xcnt 0x4                                            // 00000000A37C: BFC50004
	v_mov_b32_e32 v0, v1                                       // 00000000A380: 7E000301
	s_wait_loadcnt 0x0                                         // 00000000A384: BFC00000
	v_wmma_f32_16x16x32_f16 v[32:39], null, v[16:23], v[32:39] // 00000000A388: CC600020 1C82207C
	s_clause 0x1                                               // 00000000A390: BF850001
	global_store_b128 v4, v[36:39], s[4:5] offset:16           // 00000000A394: EE074004 12000000 00001004
	global_store_b128 v4, v[32:35], s[4:5]                     // 00000000A3A0: EE074004 10000000 00000004
	s_endpgm                                                   // 00000000A3AC: BFB00000
	s_nop 0                                                    // 00000000A3B0: BF800000
	s_nop 0                                                    // 00000000A3B4: BF800000
	s_nop 0                                                    // 00000000A3B8: BF800000
	s_nop 0                                                    // 00000000A3BC: BF800000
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

000000000000a400 <wmma_i32_16x16x16_iu8_null>:
	s_load_b128 s[4:7], s[0:1], 0x0                            // 00000000A400: F4004100 F8000000
	v_dual_mov_b32 v3, 0 :: v_dual_lshlrev_b32 v2, 2, v0       // 00000000A408: CA220080 03020082
	s_wait_xcnt 0x0                                            // 00000000A410: BFC50000
	s_load_b64 s[0:1], s[0:1], 0x10                            // 00000000A414: F4002000 F8000010
	s_wait_kmcnt 0x0                                           // 00000000A41C: BFC70000
	s_delay_alu instid0(VALU_DEP_1) | instskip(NEXT) | instid1(VALU_DEP_1)// 00000000A420: BF870091
	v_add_nc_u64_e32 v[2:3], s[6:7], v[2:3]                    // 00000000A424: 50040406
	v_mad_co_u64_u32 v[12:13], null, v0, 28, v[2:3]            // 00000000A428: D6FE7C0C 04093900
	s_clause 0x1                                               // 00000000A430: BF850001
	global_load_b32 v1, v0, s[6:7] scale_offset                // 00000000A434: EE050006 00010001 00000000
	global_load_b64 v[2:3], v0, s[0:1] scale_offset            // 00000000A440: EE054000 00010002 00000000
	s_clause 0x1                                               // 00000000A44C: BF850001
	global_load_b128 v[8:11], v[12:13], off offset:144         // 00000000A450: EE05C07C 00000008 0000900C
	global_load_b128 v[4:7], v[12:13], off offset:128          // 00000000A45C: EE05C07C 00000004 0000800C
	s_wait_loadcnt 0x3                                         // 00000000A468: BFC00003
	s_wait_xcnt 0x0                                            // 00000000A46C: BFC50000
	v_dual_lshlrev_b32 v12, 5, v0 :: v_dual_mov_b32 v0, v1     // 00000000A470: CF448085 00000101 0000000C
	s_wait_loadcnt 0x0                                         // 00000000A47C: BFC00000
	v_wmma_i32_16x16x16_iu8 v[4:11], null, v[2:3], v[4:11]     // 00000000A480: CC444004 1C12047C
	s_clause 0x1                                               // 00000000A488: BF850001
	global_store_b128 v12, v[8:11], s[4:5] offset:16           // 00000000A48C: EE074004 04000000 0000100C
	global_store_b128 v12, v[4:7], s[4:5]                      // 00000000A498: EE074004 02000000 0000000C
	s_endpgm                                                   // 00000000A4A4: BFB00000
	s_nop 0                                                    // 00000000A4A8: BF800000
	s_nop 0                                                    // 00000000A4AC: BF800000
	s_nop 0                                                    // 00000000A4B0: BF800000
	s_nop 0                                                    // 00000000A4B4: BF800000
	s_nop 0                                                    // 00000000A4B8: BF800000
	s_nop 0                                                    // 00000000A4BC: BF800000
	s_nop 0                                                    // 00000000A4C0: BF800000
	s_nop 0                                                    // 00000000A4C4: BF800000
	s_nop 0                                                    // 00000000A4C8: BF800000
	s_nop 0                                                    // 00000000A4CC: BF800000
	s_nop 0                                                    // 00000000A4D0: BF800000
	s_nop 0                                                    // 00000000A4D4: BF800000
	s_nop 0                                                    // 00000000A4D8: BF800000
	s_nop 0                                                    // 00000000A4DC: BF800000
	s_nop 0                                                    // 00000000A4E0: BF800000
	s_nop 0                                                    // 00000000A4E4: BF800000
	s_nop 0                                                    // 00000000A4E8: BF800000
	s_nop 0                                                    // 00000000A4EC: BF800000
	s_nop 0                                                    // 00000000A4F0: BF800000
	s_nop 0                                                    // 00000000A4F4: BF800000
	s_nop 0                                                    // 00000000A4F8: BF800000
	s_nop 0                                                    // 00000000A4FC: BF800000

000000000000a500 <swmmac_f32_16x16x64_f16_null>:
	s_load_b128 s[4:7], s[0:1], 0x0                            // 00000000A500: F4004100 F8000000
	v_dual_mov_b32 v3, 0 :: v_dual_lshlrev_b32 v2, 2, v0       // 00000000A508: CA220080 03020082
	s_wait_xcnt 0x0                                            // 00000000A510: BFC50000
	s_load_b64 s[0:1], s[0:1], 0x10                            // 00000000A514: F4002000 F8000010
	v_lshlrev_b32_e32 v4, 6, v0                                // 00000000A51C: 30080086
	s_wait_kmcnt 0x0                                           // 00000000A520: BFC70000
	v_add_nc_u64_e32 v[2:3], s[6:7], v[2:3]                    // 00000000A524: 50040406
	s_delay_alu instid0(VALU_DEP_1)                            // 00000000A528: BF870001
	v_mad_co_u64_u32 v[2:3], null, v0, 28, v[2:3]              // 00000000A52C: D6FE7C02 04093900
	global_load_b32 v1, v0, s[6:7] scale_offset                // 00000000A534: EE050006 00010001 00000000
	s_clause 0x3                                               // 00000000A540: BF850003
	global_load_b128 v[28:31], v4, s[0:1] offset:48            // 00000000A544: EE05C000 0000001C 00003004
	global_load_b128 v[24:27], v4, s[0:1] offset:32            // 00000000A550: EE05C000 00000018 00002004
	global_load_b128 v[20:23], v4, s[0:1] offset:16            // 00000000A55C: EE05C000 00000014 00001004
	global_load_b128 v[16:19], v4, s[0:1]                      // 00000000A568: EE05C000 00000010 00000004
	s_clause 0x1                                               // 00000000A574: BF850001
	global_load_b128 v[36:39], v[2:3], off offset:144          // 00000000A578: EE05C07C 00000024 00009002
	global_load_b128 v[32:35], v[2:3], off offset:128          // 00000000A584: EE05C07C 00000020 00008002
	s_wait_loadcnt 0x6                                         // 00000000A590: BFC00006
	s_wait_xcnt 0x0                                            // 00000000A594: BFC50000
	v_dual_lshlrev_b32 v2, 5, v0 :: v_dual_mov_b32 v0, v1      // 00000000A598: CF448085 00000101 00000002
	s_wait_loadcnt 0x0                                         // 00000000A5A4: BFC00000
	v_swmmac_f32_16x16x64_f16 v[32:39], null, v[16:31], v40    // 00000000A5A8: CC650020 1CA2207C
	s_clause 0x1                                               // 00000000A5B0: BF850001
	global_store_b128 v2, v[36:39], s[4:5] offset:16           // 00000000A5B4: EE074004 12000000 00001002
	global_store_b128 v2, v[32:35], s[4:5]                     // 00000000A5C0: EE074004 10000000 00000002
	s_endpgm                                                   // 00000000A5CC: BFB00000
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

000000000000a600 <swmmac_i32_16x16x128_iu8_null>:
	s_load_b128 s[4:7], s[0:1], 0x0                            // 00000000A600: F4004100 F8000000
	v_dual_mov_b32 v3, 0 :: v_dual_lshlrev_b32 v2, 2, v0       // 00000000A608: CA220080 03020082
	s_wait_xcnt 0x0                                            // 00000000A610: BFC50000
	s_load_b64 s[0:1], s[0:1], 0x10                            // 00000000A614: F4002000 F8000010
	v_lshlrev_b32_e32 v4, 6, v0                                // 00000000A61C: 30080086
	s_wait_kmcnt 0x0                                           // 00000000A620: BFC70000
	v_add_nc_u64_e32 v[2:3], s[6:7], v[2:3]                    // 00000000A624: 50040406
	s_delay_alu instid0(VALU_DEP_1)                            // 00000000A628: BF870001
	v_mad_co_u64_u32 v[2:3], null, v0, 28, v[2:3]              // 00000000A62C: D6FE7C02 04093900
	global_load_b32 v1, v0, s[6:7] scale_offset                // 00000000A634: EE050006 00010001 00000000
	s_clause 0x3                                               // 00000000A640: BF850003
	global_load_b128 v[28:31], v4, s[0:1] offset:48            // 00000000A644: EE05C000 0000001C 00003004
	global_load_b128 v[24:27], v4, s[0:1] offset:32            // 00000000A650: EE05C000 00000018 00002004
	global_load_b128 v[20:23], v4, s[0:1] offset:16            // 00000000A65C: EE05C000 00000014 00001004
	global_load_b128 v[16:19], v4, s[0:1]                      // 00000000A668: EE05C000 00000010 00000004
	s_clause 0x1                                               // 00000000A674: BF850001
	global_load_b128 v[36:39], v[2:3], off offset:144          // 00000000A678: EE05C07C 00000024 00009002
	global_load_b128 v[32:35], v[2:3], off offset:128          // 00000000A684: EE05C07C 00000020 00008002
	s_wait_loadcnt 0x6                                         // 00000000A690: BFC00006
	s_wait_xcnt 0x0                                            // 00000000A694: BFC50000
	v_dual_lshlrev_b32 v2, 5, v0 :: v_dual_mov_b32 v0, v1      // 00000000A698: CF448085 00000101 00000002
	s_wait_loadcnt 0x0                                         // 00000000A6A4: BFC00000
	v_swmmac_i32_16x16x128_iu8 v[32:39], null, v[16:31], v[40:41]// 00000000A6A8: CC7B0020 1CA2207C
	s_clause 0x1                                               // 00000000A6B0: BF850001
	global_store_b128 v2, v[36:39], s[4:5] offset:16           // 00000000A6B4: EE074004 12000000 00001002
	global_store_b128 v2, v[32:35], s[4:5]                     // 00000000A6C0: EE074004 10000000 00000002
	s_endpgm                                                   // 00000000A6CC: BFB00000
	s_nop 0                                                    // 00000000A6D0: BF800000
	s_nop 0                                                    // 00000000A6D4: BF800000
	s_nop 0                                                    // 00000000A6D8: BF800000
	s_nop 0                                                    // 00000000A6DC: BF800000
	s_nop 0                                                    // 00000000A6E0: BF800000
	s_nop 0                                                    // 00000000A6E4: BF800000
	s_nop 0                                                    // 00000000A6E8: BF800000
	s_nop 0                                                    // 00000000A6EC: BF800000
	s_nop 0                                                    // 00000000A6F0: BF800000
	s_nop 0                                                    // 00000000A6F4: BF800000
	s_nop 0                                                    // 00000000A6F8: BF800000
	s_nop 0                                                    // 00000000A6FC: BF800000

000000000000a700 <swmmac_f32_16x16x32_f16_null>:
	s_load_b128 s[4:7], s[0:1], 0x0                            // 00000000A700: F4004100 F8000000
	v_dual_mov_b32 v3, 0 :: v_dual_lshlrev_b32 v2, 2, v0       // 00000000A708: CA220080 03020082
	s_wait_xcnt 0x0                                            // 00000000A710: BFC50000
	s_load_b64 s[0:1], s[0:1], 0x10                            // 00000000A714: F4002000 F8000010
	v_lshlrev_b32_e32 v12, 5, v0                               // 00000000A71C: 30180085
	s_wait_kmcnt 0x0                                           // 00000000A720: BFC70000
	v_add_nc_u64_e32 v[2:3], s[6:7], v[2:3]                    // 00000000A724: 50040406
	s_delay_alu instid0(VALU_DEP_1)                            // 00000000A728: BF870001
	v_mad_co_u64_u32 v[2:3], null, v0, 28, v[2:3]              // 00000000A72C: D6FE7C02 04093900
	global_load_b32 v1, v0, s[6:7] scale_offset                // 00000000A734: EE050006 00010001 00000000
	s_clause 0x1                                               // 00000000A740: BF850001
	global_load_b128 v[20:23], v12, s[0:1] offset:16           // 00000000A744: EE05C000 00000014 0000100C
	global_load_b128 v[16:19], v12, s[0:1]                     // 00000000A750: EE05C000 00000010 0000000C
	s_clause 0x1                                               // 00000000A75C: BF850001
	global_load_b128 v[8:11], v[2:3], off offset:144           // 00000000A760: EE05C07C 00000008 00009002
	global_load_b128 v[4:7], v[2:3], off offset:128            // 00000000A76C: EE05C07C 00000004 00008002
	s_wait_loadcnt 0x4                                         // 00000000A778: BFC00004
	s_wait_xcnt 0x4                                            // 00000000A77C: BFC50004
	v_mov_b32_e32 v0, v1                                       // 00000000A780: 7E000301
	s_wait_loadcnt 0x0                                         // 00000000A784: BFC00000
	v_swmmac_f32_16x16x32_f16 v[4:11], null, v[16:23], v12     // 00000000A788: CC504004 1C32207C
	s_clause 0x1                                               // 00000000A790: BF850001
	global_store_b128 v12, v[8:11], s[4:5] offset:16           // 00000000A794: EE074004 04000000 0000100C
	global_store_b128 v12, v[4:7], s[4:5]                      // 00000000A7A0: EE074004 02000000 0000000C
	s_endpgm                                                   // 00000000A7AC: BFB00000
	s_nop 0                                                    // 00000000A7B0: BF800000
	s_nop 0                                                    // 00000000A7B4: BF800000
	s_nop 0                                                    // 00000000A7B8: BF800000
	s_nop 0                                                    // 00000000A7BC: BF800000
	s_nop 0                                                    // 00000000A7C0: BF800000
	s_nop 0                                                    // 00000000A7C4: BF800000
	s_nop 0                                                    // 00000000A7C8: BF800000
	s_nop 0                                                    // 00000000A7CC: BF800000
	s_nop 0                                                    // 00000000A7D0: BF800000
	s_nop 0                                                    // 00000000A7D4: BF800000
	s_nop 0                                                    // 00000000A7D8: BF800000
	s_nop 0                                                    // 00000000A7DC: BF800000
	s_nop 0                                                    // 00000000A7E0: BF800000
	s_nop 0                                                    // 00000000A7E4: BF800000
	s_nop 0                                                    // 00000000A7E8: BF800000
	s_nop 0                                                    // 00000000A7EC: BF800000
	s_nop 0                                                    // 00000000A7F0: BF800000
	s_nop 0                                                    // 00000000A7F4: BF800000
	s_nop 0                                                    // 00000000A7F8: BF800000
	s_nop 0                                                    // 00000000A7FC: BF800000

000000000000a800 <wmma_f32_32x16x128_f4_null>:
	s_load_b128 s[4:7], s[0:1], 0x0                            // 00000000A800: F4004100 F8000000
	v_dual_mov_b32 v3, 0 :: v_dual_lshlrev_b32 v2, 2, v0       // 00000000A808: CA220080 03020082
	s_wait_xcnt 0x0                                            // 00000000A810: BFC50000
	s_load_b64 s[0:1], s[0:1], 0x10                            // 00000000A814: F4002000 F8000010
	v_lshlrev_b32_e32 v4, 5, v0                                // 00000000A81C: 30080085
	s_wait_kmcnt 0x0                                           // 00000000A820: BFC70000
	v_add_nc_u64_e32 v[2:3], s[6:7], v[2:3]                    // 00000000A824: 50040406
	s_delay_alu instid0(VALU_DEP_1)                            // 00000000A828: BF870001
	v_mad_co_u64_u32 v[2:3], null, v0, 60, v[2:3]              // 00000000A82C: D6FE7C02 04097900
	global_load_b32 v1, v0, s[6:7] scale_offset                // 00000000A834: EE050006 00010001 00000000
	s_clause 0x1                                               // 00000000A840: BF850001
	global_load_b128 v[20:23], v4, s[0:1] offset:16            // 00000000A844: EE05C000 00000014 00001004
	global_load_b128 v[16:19], v4, s[0:1]                      // 00000000A850: EE05C000 00000010 00000004
	s_clause 0x3                                               // 00000000A85C: BF850003
	global_load_b128 v[44:47], v[2:3], off offset:176          // 00000000A860: EE05C07C 0000002C 0000B002
	global_load_b128 v[40:43], v[2:3], off offset:160          // 00000000A86C: EE05C07C 00000028 0000A002
	global_load_b128 v[36:39], v[2:3], off offset:144          // 00000000A878: EE05C07C 00000024 00009002
	global_load_b128 v[32:35], v[2:3], off offset:128          // 00000000A884: EE05C07C 00000020 00008002
	s_wait_loadcnt 0x6                                         // 00000000A890: BFC00006
	s_wait_xcnt 0x0                                            // 00000000A894: BFC50000
	v_dual_lshlrev_b32 v2, 6, v0 :: v_dual_mov_b32 v0, v1      // 00000000A898: CF448086 00000101 00000002
	s_wait_loadcnt 0x0                                         // 00000000A8A4: BFC00000
	v_wmma_f32_32x16x128_f4 v[32:47], null, v[16:23], v[32:47] // 00000000A8A8: CC884020 1C82207C
	s_clause 0x3                                               // 00000000A8B0: BF850003
	global_store_b128 v2, v[44:47], s[4:5] offset:48           // 00000000A8B4: EE074004 16000000 00003002
	global_store_b128 v2, v[40:43], s[4:5] offset:32           // 00000000A8C0: EE074004 14000000 00002002
	global_store_b128 v2, v[36:39], s[4:5] offset:16           // 00000000A8CC: EE074004 12000000 00001002
	global_store_b128 v2, v[32:35], s[4:5]                     // 00000000A8D8: EE074004 10000000 00000002
	s_endpgm                                                   // 00000000A8E4: BFB00000
	s_nop 0                                                    // 00000000A8E8: BF800000
	s_nop 0                                                    // 00000000A8EC: BF800000
	s_nop 0                                                    // 00000000A8F0: BF800000
	s_nop 0                                                    // 00000000A8F4: BF800000
	s_nop 0                                                    // 00000000A8F8: BF800000
	s_nop 0                                                    // 00000000A8FC: BF800000

000000000000a900 <swmmac_f32_16x16x32_f16_k0>:
	s_clause 0x1                                               // 00000000A900: BF850001
	s_load_b128 s[4:7], s[0:1], 0x0                            // 00000000A904: F4004100 F8000000
	s_load_b64 s[2:3], s[0:1], 0x10                            // 00000000A90C: F4002080 F8000010
	v_dual_mov_b32 v23, 0 :: v_dual_lshlrev_b32 v22, 4, v0     // 00000000A914: CA220080 17160084
	v_mul_hi_i32_i24_e32 v5, 0xffffffe4, v0                    // 00000000A91C: 140A00FF FFFFFFE4
	v_mul_i32_i24_e32 v4, 0xffffffe4, v0                       // 00000000A924: 120800FF FFFFFFE4
	s_wait_kmcnt 0x0                                           // 00000000A92C: BFC70000
	s_delay_alu instid0(VALU_DEP_3) | instskip(NEXT) | instid1(VALU_DEP_1)// 00000000A930: BF870093
	v_add_nc_u64_e32 v[2:3], s[6:7], v[22:23]                  // 00000000A934: 50042C06
	v_add_nc_u64_e32 v[24:25], v[2:3], v[22:23]                // 00000000A938: 50302D02
	v_lshlrev_b32_e32 v22, 5, v0                               // 00000000A93C: 302C0085
	s_delay_alu instid0(VALU_DEP_1) | instskip(NEXT) | instid1(VALU_DEP_1)// 00000000A940: BF870091
	v_add_nc_u64_e32 v[2:3], s[2:3], v[22:23]                  // 00000000A944: 50042C02
	v_add_nc_u64_e32 v[26:27], v[2:3], v[4:5]                  // 00000000A948: 50340902
	global_load_b128 v[18:21], v0, s[6:7] scale_offset         // 00000000A94C: EE05C006 00010012 00000000
	global_load_b128 v[6:9], v22, s[2:3] offset:16             // 00000000A958: EE05C002 00000006 00001016
	s_clause 0x1                                               // 00000000A964: BF850001
	global_load_b128 v[14:17], v[24:25], off offset:528        // 00000000A968: EE05C07C 0000000E 00021018
	global_load_b128 v[10:13], v[24:25], off offset:512        // 00000000A974: EE05C07C 0000000A 00020018
	s_clause 0x1                                               // 00000000A980: BF850001
	global_load_b128 v[2:5], v22, s[2:3]                       // 00000000A984: EE05C002 00000002 00000016
	global_load_b32 v1, v[26:27], off offset:1024              // 00000000A990: EE05007C 00000001 0004001A
	s_wait_loadcnt 0x0                                         // 00000000A99C: BFC00000
	v_swmmac_f32_16x16x32_f16 v[10:17], v[18:21], v[2:9], v1   // 00000000A9A0: CC50400A 1C060512
	s_clause 0x1                                               // 00000000A9A8: BF850001
	global_store_b128 v22, v[14:17], s[4:5] offset:16          // 00000000A9AC: EE074004 07000000 00001016
	global_store_b128 v22, v[10:13], s[4:5]                    // 00000000A9B8: EE074004 05000000 00000016
	s_endpgm                                                   // 00000000A9C4: BFB00000
	s_nop 0                                                    // 00000000A9C8: BF800000
	s_nop 0                                                    // 00000000A9CC: BF800000
	s_nop 0                                                    // 00000000A9D0: BF800000
	s_nop 0                                                    // 00000000A9D4: BF800000
	s_nop 0                                                    // 00000000A9D8: BF800000
	s_nop 0                                                    // 00000000A9DC: BF800000
	s_nop 0                                                    // 00000000A9E0: BF800000
	s_nop 0                                                    // 00000000A9E4: BF800000
	s_nop 0                                                    // 00000000A9E8: BF800000
	s_nop 0                                                    // 00000000A9EC: BF800000
	s_nop 0                                                    // 00000000A9F0: BF800000
	s_nop 0                                                    // 00000000A9F4: BF800000
	s_nop 0                                                    // 00000000A9F8: BF800000
	s_nop 0                                                    // 00000000A9FC: BF800000

000000000000aa00 <swmmac_f32_16x16x32_bf16_k1>:
	s_clause 0x1                                               // 00000000AA00: BF850001
	s_load_b128 s[4:7], s[0:1], 0x0                            // 00000000AA04: F4004100 F8000000
	s_load_b64 s[2:3], s[0:1], 0x10                            // 00000000AA0C: F4002080 F8000010
	v_dual_mov_b32 v23, 0 :: v_dual_lshlrev_b32 v22, 4, v0     // 00000000AA14: CA220080 17160084
	v_mul_hi_i32_i24_e32 v5, 0xffffffe4, v0                    // 00000000AA1C: 140A00FF FFFFFFE4
	v_mul_i32_i24_e32 v4, 0xffffffe4, v0                       // 00000000AA24: 120800FF FFFFFFE4
	s_wait_kmcnt 0x0                                           // 00000000AA2C: BFC70000
	s_delay_alu instid0(VALU_DEP_3) | instskip(NEXT) | instid1(VALU_DEP_1)// 00000000AA30: BF870093
	v_add_nc_u64_e32 v[2:3], s[6:7], v[22:23]                  // 00000000AA34: 50042C06
	v_add_nc_u64_e32 v[24:25], v[2:3], v[22:23]                // 00000000AA38: 50302D02
	v_lshlrev_b32_e32 v22, 5, v0                               // 00000000AA3C: 302C0085
	s_delay_alu instid0(VALU_DEP_1) | instskip(NEXT) | instid1(VALU_DEP_1)// 00000000AA40: BF870091
	v_add_nc_u64_e32 v[2:3], s[2:3], v[22:23]                  // 00000000AA44: 50042C02
	v_add_nc_u64_e32 v[26:27], v[2:3], v[4:5]                  // 00000000AA48: 50340902
	global_load_b128 v[18:21], v0, s[6:7] scale_offset         // 00000000AA4C: EE05C006 00010012 00000000
	global_load_b128 v[6:9], v22, s[2:3] offset:16             // 00000000AA58: EE05C002 00000006 00001016
	s_clause 0x1                                               // 00000000AA64: BF850001
	global_load_b128 v[14:17], v[24:25], off offset:528        // 00000000AA68: EE05C07C 0000000E 00021018
	global_load_b128 v[10:13], v[24:25], off offset:512        // 00000000AA74: EE05C07C 0000000A 00020018
	s_clause 0x1                                               // 00000000AA80: BF850001
	global_load_b128 v[2:5], v22, s[2:3]                       // 00000000AA84: EE05C002 00000002 00000016
	global_load_b32 v1, v[26:27], off offset:1024              // 00000000AA90: EE05007C 00000001 0004001A
	s_wait_loadcnt 0x0                                         // 00000000AA9C: BFC00000
	v_swmmac_f32_16x16x32_bf16 v[10:17], v[18:21], v[2:9], v1 index_key:1// 00000000AAA0: CC51480A 1C060512
	s_clause 0x1                                               // 00000000AAA8: BF850001
	global_store_b128 v22, v[14:17], s[4:5] offset:16          // 00000000AAAC: EE074004 07000000 00001016
	global_store_b128 v22, v[10:13], s[4:5]                    // 00000000AAB8: EE074004 05000000 00000016
	s_endpgm                                                   // 00000000AAC4: BFB00000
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

000000000000ab00 <swmmac_f16_16x16x32_f16_k1>:
	s_clause 0x1                                               // 00000000AB00: BF850001
	s_load_b64 s[2:3], s[0:1], 0x10                            // 00000000AB04: F4002080 F8000010
	s_load_b128 s[4:7], s[0:1], 0x0                            // 00000000AB0C: F4004100 F8000000
	v_dual_mov_b32 v19, 0 :: v_dual_lshlrev_b32 v18, 5, v0     // 00000000AB14: CA220080 13120085
	v_mul_hi_i32_i24_e32 v5, 0xffffffe4, v0                    // 00000000AB1C: 140A00FF FFFFFFE4
	v_mul_i32_i24_e32 v4, 0xffffffe4, v0                       // 00000000AB24: 120800FF FFFFFFE4
	s_wait_kmcnt 0x0                                           // 00000000AB2C: BFC70000
	s_delay_alu instid0(VALU_DEP_3) | instskip(NEXT) | instid1(VALU_DEP_1)// 00000000AB30: BF870093
	v_add_nc_u64_e32 v[2:3], s[2:3], v[18:19]                  // 00000000AB34: 50042402
	v_add_nc_u64_e32 v[20:21], v[2:3], v[4:5]                  // 00000000AB38: 50280902
	s_clause 0x1                                               // 00000000AB3C: BF850001
	global_load_b128 v[10:13], v0, s[6:7] scale_offset         // 00000000AB40: EE05C006 0001000A 00000000
	global_load_b128 v[14:17], v0, s[6:7] offset:512 scale_offset// 00000000AB4C: EE05C006 0001000E 00020000
	s_clause 0x2                                               // 00000000AB58: BF850002
	global_load_b128 v[6:9], v18, s[2:3] offset:16             // 00000000AB5C: EE05C002 00000006 00001012
	global_load_b128 v[2:5], v18, s[2:3]                       // 00000000AB68: EE05C002 00000002 00000012
	global_load_b32 v1, v[20:21], off offset:1024              // 00000000AB74: EE05007C 00000001 00040014
	s_wait_loadcnt 0x0                                         // 00000000AB80: BFC00000
	v_swmmac_f16_16x16x32_f16 v[14:17], v[10:13], v[2:9], v1 index_key:1// 00000000AB84: CC52480E 1C06050A
	global_store_b128 v0, v[14:17], s[4:5] scale_offset        // 00000000AB8C: EE074004 07010000 00000000
	s_endpgm                                                   // 00000000AB98: BFB00000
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

000000000000ac00 <swmmac_bf16_16x16x32_bf16_k0>:
	s_clause 0x1                                               // 00000000AC00: BF850001
	s_load_b64 s[2:3], s[0:1], 0x10                            // 00000000AC04: F4002080 F8000010
	s_load_b128 s[4:7], s[0:1], 0x0                            // 00000000AC0C: F4004100 F8000000
	v_dual_mov_b32 v19, 0 :: v_dual_lshlrev_b32 v18, 5, v0     // 00000000AC14: CA220080 13120085
	v_mul_hi_i32_i24_e32 v5, 0xffffffe4, v0                    // 00000000AC1C: 140A00FF FFFFFFE4
	v_mul_i32_i24_e32 v4, 0xffffffe4, v0                       // 00000000AC24: 120800FF FFFFFFE4
	s_wait_kmcnt 0x0                                           // 00000000AC2C: BFC70000
	s_delay_alu instid0(VALU_DEP_3) | instskip(NEXT) | instid1(VALU_DEP_1)// 00000000AC30: BF870093
	v_add_nc_u64_e32 v[2:3], s[2:3], v[18:19]                  // 00000000AC34: 50042402
	v_add_nc_u64_e32 v[20:21], v[2:3], v[4:5]                  // 00000000AC38: 50280902
	s_clause 0x1                                               // 00000000AC3C: BF850001
	global_load_b128 v[10:13], v0, s[6:7] scale_offset         // 00000000AC40: EE05C006 0001000A 00000000
	global_load_b128 v[14:17], v0, s[6:7] offset:512 scale_offset// 00000000AC4C: EE05C006 0001000E 00020000
	s_clause 0x2                                               // 00000000AC58: BF850002
	global_load_b128 v[6:9], v18, s[2:3] offset:16             // 00000000AC5C: EE05C002 00000006 00001012
	global_load_b128 v[2:5], v18, s[2:3]                       // 00000000AC68: EE05C002 00000002 00000012
	global_load_b32 v1, v[20:21], off offset:1024              // 00000000AC74: EE05007C 00000001 00040014
	s_wait_loadcnt 0x0                                         // 00000000AC80: BFC00000
	v_swmmac_bf16_16x16x32_bf16 v[14:17], v[10:13], v[2:9], v1 // 00000000AC84: CC53400E 1C06050A
	global_store_b128 v0, v[14:17], s[4:5] scale_offset        // 00000000AC8C: EE074004 07010000 00000000
	s_endpgm                                                   // 00000000AC98: BFB00000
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

000000000000ad00 <swmmac_i32_16x16x32_iu8_k1_su>:
	s_clause 0x1                                               // 00000000AD00: BF850001
	s_load_b128 s[4:7], s[0:1], 0x0                            // 00000000AD04: F4004100 F8000000
	s_load_b64 s[2:3], s[0:1], 0x10                            // 00000000AD0C: F4002080 F8000010
	v_dual_mov_b32 v3, 0 :: v_dual_lshlrev_b32 v2, 3, v0       // 00000000AD14: CA220080 03020083
	v_mul_hi_i32_i24_e32 v7, -12, v0                           // 00000000AD1C: 140E00CC
	v_mul_i32_i24_e32 v6, -12, v0                              // 00000000AD20: 120C00CC
	s_wait_kmcnt 0x0                                           // 00000000AD24: BFC70000
	s_delay_alu instid0(VALU_DEP_3) | instskip(SKIP_1) | instid1(VALU_DEP_1)// 00000000AD28: BF8700A3
	v_add_nc_u64_e32 v[4:5], s[6:7], v[2:3]                    // 00000000AD2C: 50080406
	v_lshlrev_b32_e32 v2, 4, v0                                // 00000000AD30: 30040084
	v_add_nc_u64_e32 v[2:3], s[2:3], v[2:3]                    // 00000000AD34: 50040402
	s_delay_alu instid0(VALU_DEP_3) | instskip(NEXT) | instid1(VALU_DEP_2)// 00000000AD38: BF870113
	v_mad_co_u64_u32 v[14:15], null, v0, 24, v[4:5]            // 00000000AD3C: D6FE7C0E 04113100
	v_add_nc_u64_e32 v[16:17], v[2:3], v[6:7]                  // 00000000AD44: 50200D02
	s_clause 0x1                                               // 00000000AD48: BF850001
	global_load_b64 v[18:19], v0, s[6:7] scale_offset          // 00000000AD4C: EE054006 00010012 00000000
	global_load_b128 v[10:13], v0, s[2:3] scale_offset         // 00000000AD58: EE05C002 0001000A 00000000
	s_clause 0x1                                               // 00000000AD64: BF850001
	global_load_b128 v[6:9], v[14:15], off offset:272          // 00000000AD68: EE05C07C 00000006 0001100E
	global_load_b128 v[2:5], v[14:15], off offset:256          // 00000000AD74: EE05C07C 00000002 0001000E
	global_load_b32 v1, v[16:17], off offset:512               // 00000000AD80: EE05007C 00000001 00020010
	s_wait_xcnt 0x3                                            // 00000000AD8C: BFC50003
	v_lshlrev_b32_e32 v0, 5, v0                                // 00000000AD90: 30000085
	s_wait_loadcnt 0x0                                         // 00000000AD94: BFC00000
	v_swmmac_i32_16x16x32_iu8 v[2:9], v[18:19], v[10:13], v1 index_key:1 neg_lo:[1,0,0]// 00000000AD98: CC544802 3C061512
	s_clause 0x1                                               // 00000000ADA0: BF850001
	global_store_b128 v0, v[6:9], s[4:5] offset:16             // 00000000ADA4: EE074004 03000000 00001000
	global_store_b128 v0, v[2:5], s[4:5]                       // 00000000ADB0: EE074004 01000000 00000000
	s_endpgm                                                   // 00000000ADBC: BFB00000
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

000000000000ae00 <swmmac_i32_16x16x32_iu4_k0_us>:
	s_clause 0x1                                               // 00000000AE00: BF850001
	s_load_b128 s[4:7], s[0:1], 0x0                            // 00000000AE04: F4004100 F8000000
	s_load_b64 s[2:3], s[0:1], 0x10                            // 00000000AE0C: F4002080 F8000010
	v_dual_mov_b32 v3, 0 :: v_dual_lshlrev_b32 v2, 2, v0       // 00000000AE14: CA220080 03020082
	s_delay_alu instid0(VALU_DEP_1) | instskip(SKIP_1) | instid1(VALU_DEP_2)// 00000000AE1C: BF870121
	v_dual_mov_b32 v5, v3 :: v_dual_lshlrev_b32 v4, 3, v0      // 00000000AE20: CA220103 05040083
	s_wait_kmcnt 0x0                                           // 00000000AE28: BFC70000
	v_add_nc_u64_e32 v[6:7], s[6:7], v[2:3]                    // 00000000AE2C: 500C0406
	v_sub_nc_u64_e32 v[2:3], 0, v[2:3]                         // 00000000AE30: 52040480
	s_delay_alu instid0(VALU_DEP_3) | instskip(NEXT) | instid1(VALU_DEP_3)// 00000000AE34: BF870193
	v_add_nc_u64_e32 v[4:5], s[2:3], v[4:5]                    // 00000000AE38: 50080802
	v_mad_co_u64_u32 v[10:11], null, v0, 28, v[6:7]            // 00000000AE3C: D6FE7C0A 04193900
	s_delay_alu instid0(VALU_DEP_2)                            // 00000000AE44: BF870002
	v_add_nc_u64_e32 v[12:13], v[4:5], v[2:3]                  // 00000000AE48: 50180504
	s_clause 0x2                                               // 00000000AE4C: BF850002
	global_load_b32 v1, v0, s[6:7] scale_offset                // 00000000AE50: EE050006 00010001 00000000
	global_load_b64 v[14:15], v0, s[2:3] scale_offset          // 00000000AE5C: EE054002 0001000E 00000000
	global_load_b32 v16, v[12:13], off offset:256              // 00000000AE68: EE05007C 00000010 0001000C
	s_clause 0x1                                               // 00000000AE74: BF850001
	global_load_b128 v[6:9], v[10:11], off offset:144          // 00000000AE78: EE05C07C 00000006 0000900A
	global_load_b128 v[2:5], v[10:11], off offset:128          // 00000000AE84: EE05C07C 00000002 0000800A
	s_wait_xcnt 0x3                                            // 00000000AE90: BFC50003
	v_lshlrev_b32_e32 v0, 5, v0                                // 00000000AE94: 30000085
	s_wait_loadcnt 0x0                                         // 00000000AE98: BFC00000
	v_swmmac_i32_16x16x32_iu4 v[2:9], v1, v[14:15], v16 neg_lo:[0,1,0]// 00000000AE9C: CC554002 5C421D01
	s_clause 0x1                                               // 00000000AEA4: BF850001
	global_store_b128 v0, v[6:9], s[4:5] offset:16             // 00000000AEA8: EE074004 03000000 00001000
	global_store_b128 v0, v[2:5], s[4:5]                       // 00000000AEB4: EE074004 01000000 00000000
	s_endpgm                                                   // 00000000AEC0: BFB00000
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

000000000000af00 <swmmac_i32_16x16x32_iu4_k1_ss>:
	s_clause 0x1                                               // 00000000AF00: BF850001
	s_load_b128 s[4:7], s[0:1], 0x0                            // 00000000AF04: F4004100 F8000000
	s_load_b64 s[2:3], s[0:1], 0x10                            // 00000000AF0C: F4002080 F8000010
	v_dual_mov_b32 v3, 0 :: v_dual_lshlrev_b32 v2, 2, v0       // 00000000AF14: CA220080 03020082
	s_delay_alu instid0(VALU_DEP_1) | instskip(SKIP_1) | instid1(VALU_DEP_2)// 00000000AF1C: BF870121
	v_dual_mov_b32 v5, v3 :: v_dual_lshlrev_b32 v4, 3, v0      // 00000000AF20: CA220103 05040083
	s_wait_kmcnt 0x0                                           // 00000000AF28: BFC70000
	v_add_nc_u64_e32 v[6:7], s[6:7], v[2:3]                    // 00000000AF2C: 500C0406
	v_sub_nc_u64_e32 v[2:3], 0, v[2:3]                         // 00000000AF30: 52040480
	s_delay_alu instid0(VALU_DEP_3) | instskip(NEXT) | instid1(VALU_DEP_3)// 00000000AF34: BF870193
	v_add_nc_u64_e32 v[4:5], s[2:3], v[4:5]                    // 00000000AF38: 50080802
	v_mad_co_u64_u32 v[10:11], null, v0, 28, v[6:7]            // 00000000AF3C: D6FE7C0A 04193900
	s_delay_alu instid0(VALU_DEP_2)                            // 00000000AF44: BF870002
	v_add_nc_u64_e32 v[12:13], v[4:5], v[2:3]                  // 00000000AF48: 50180504
	s_clause 0x2                                               // 00000000AF4C: BF850002
	global_load_b32 v1, v0, s[6:7] scale_offset                // 00000000AF50: EE050006 00010001 00000000
	global_load_b64 v[14:15], v0, s[2:3] scale_offset          // 00000000AF5C: EE054002 0001000E 00000000
	global_load_b32 v16, v[12:13], off offset:256              // 00000000AF68: EE05007C 00000010 0001000C
	s_clause 0x1                                               // 00000000AF74: BF850001
	global_load_b128 v[6:9], v[10:11], off offset:144          // 00000000AF78: EE05C07C 00000006 0000900A
	global_load_b128 v[2:5], v[10:11], off offset:128          // 00000000AF84: EE05C07C 00000002 0000800A
	s_wait_xcnt 0x3                                            // 00000000AF90: BFC50003
	v_lshlrev_b32_e32 v0, 5, v0                                // 00000000AF94: 30000085
	s_wait_loadcnt 0x0                                         // 00000000AF98: BFC00000
	v_swmmac_i32_16x16x32_iu4 v[2:9], v1, v[14:15], v16 index_key:1 neg_lo:[1,1,0]// 00000000AF9C: CC554802 7C421D01
	s_clause 0x1                                               // 00000000AFA4: BF850001
	global_store_b128 v0, v[6:9], s[4:5] offset:16             // 00000000AFA8: EE074004 03000000 00001000
	global_store_b128 v0, v[2:5], s[4:5]                       // 00000000AFB4: EE074004 01000000 00000000
	s_endpgm                                                   // 00000000AFC0: BFB00000
	s_nop 0                                                    // 00000000AFC4: BF800000
	s_nop 0                                                    // 00000000AFC8: BF800000
	s_nop 0                                                    // 00000000AFCC: BF800000
	s_nop 0                                                    // 00000000AFD0: BF800000
	s_nop 0                                                    // 00000000AFD4: BF800000
	s_nop 0                                                    // 00000000AFD8: BF800000
	s_nop 0                                                    // 00000000AFDC: BF800000
	s_nop 0                                                    // 00000000AFE0: BF800000
	s_nop 0                                                    // 00000000AFE4: BF800000
	s_nop 0                                                    // 00000000AFE8: BF800000
	s_nop 0                                                    // 00000000AFEC: BF800000
	s_nop 0                                                    // 00000000AFF0: BF800000
	s_nop 0                                                    // 00000000AFF4: BF800000
	s_nop 0                                                    // 00000000AFF8: BF800000
	s_nop 0                                                    // 00000000AFFC: BF800000

000000000000b000 <swmmac_i32_16x16x64_iu4_k0_ss>:
	s_clause 0x1                                               // 00000000B000: BF850001
	s_load_b128 s[4:7], s[0:1], 0x0                            // 00000000B004: F4004100 F8000000
	s_load_b64 s[2:3], s[0:1], 0x10                            // 00000000B00C: F4002080 F8000010
	v_dual_mov_b32 v3, 0 :: v_dual_lshlrev_b32 v2, 3, v0       // 00000000B014: CA220080 03020083
	v_mul_hi_i32_i24_e32 v7, -12, v0                           // 00000000B01C: 140E00CC
	v_mul_i32_i24_e32 v6, -12, v0                              // 00000000B020: 120C00CC
	s_wait_kmcnt 0x0                                           // 00000000B024: BFC70000
	s_delay_alu instid0(VALU_DEP_3) | instskip(SKIP_1) | instid1(VALU_DEP_1)// 00000000B028: BF8700A3
	v_add_nc_u64_e32 v[4:5], s[6:7], v[2:3]                    // 00000000B02C: 50080406
	v_lshlrev_b32_e32 v2, 4, v0                                // 00000000B030: 30040084
	v_add_nc_u64_e32 v[2:3], s[2:3], v[2:3]                    // 00000000B034: 50040402
	s_delay_alu instid0(VALU_DEP_3) | instskip(NEXT) | instid1(VALU_DEP_2)// 00000000B038: BF870113
	v_mad_co_u64_u32 v[14:15], null, v0, 24, v[4:5]            // 00000000B03C: D6FE7C0E 04113100
	v_add_nc_u64_e32 v[16:17], v[2:3], v[6:7]                  // 00000000B044: 50200D02
	s_clause 0x1                                               // 00000000B048: BF850001
	global_load_b64 v[18:19], v0, s[6:7] scale_offset          // 00000000B04C: EE054006 00010012 00000000
	global_load_b128 v[10:13], v0, s[2:3] scale_offset         // 00000000B058: EE05C002 0001000A 00000000
	s_clause 0x1                                               // 00000000B064: BF850001
	global_load_b128 v[6:9], v[14:15], off offset:272          // 00000000B068: EE05C07C 00000006 0001100E
	global_load_b128 v[2:5], v[14:15], off offset:256          // 00000000B074: EE05C07C 00000002 0001000E
	global_load_b32 v1, v[16:17], off offset:512               // 00000000B080: EE05007C 00000001 00020010
	s_wait_xcnt 0x3                                            // 00000000B08C: BFC50003
	v_lshlrev_b32_e32 v0, 5, v0                                // 00000000B090: 30000085
	s_wait_loadcnt 0x0                                         // 00000000B094: BFC00000
	v_swmmac_i32_16x16x64_iu4 v[2:9], v[18:19], v[10:13], v1 neg_lo:[1,1,0]// 00000000B098: CC564002 7C061512
	s_clause 0x1                                               // 00000000B0A0: BF850001
	global_store_b128 v0, v[6:9], s[4:5] offset:16             // 00000000B0A4: EE074004 03000000 00001000
	global_store_b128 v0, v[2:5], s[4:5]                       // 00000000B0B0: EE074004 01000000 00000000
	s_endpgm                                                   // 00000000B0BC: BFB00000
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

000000000000b100 <swmmac_f32_16x16x32_fp8_fp8_k0>:
	s_clause 0x1                                               // 00000000B100: BF850001
	s_load_b128 s[4:7], s[0:1], 0x0                            // 00000000B104: F4004100 F8000000
	s_load_b64 s[2:3], s[0:1], 0x10                            // 00000000B10C: F4002080 F8000010
	v_dual_mov_b32 v3, 0 :: v_dual_lshlrev_b32 v2, 3, v0       // 00000000B114: CA220080 03020083
	v_mul_hi_i32_i24_e32 v7, -12, v0                           // 00000000B11C: 140E00CC
	v_mul_i32_i24_e32 v6, -12, v0                              // 00000000B120: 120C00CC
	s_wait_kmcnt 0x0                                           // 00000000B124: BFC70000
	s_delay_alu instid0(VALU_DEP_3) | instskip(SKIP_1) | instid1(VALU_DEP_1)// 00000000B128: BF8700A3
	v_add_nc_u64_e32 v[4:5], s[6:7], v[2:3]                    // 00000000B12C: 50080406
	v_lshlrev_b32_e32 v2, 4, v0                                // 00000000B130: 30040084
	v_add_nc_u64_e32 v[2:3], s[2:3], v[2:3]                    // 00000000B134: 50040402
	s_delay_alu instid0(VALU_DEP_3) | instskip(NEXT) | instid1(VALU_DEP_2)// 00000000B138: BF870113
	v_mad_co_u64_u32 v[14:15], null, v0, 24, v[4:5]            // 00000000B13C: D6FE7C0E 04113100
	v_add_nc_u64_e32 v[16:17], v[2:3], v[6:7]                  // 00000000B144: 50200D02
	s_clause 0x1                                               // 00000000B148: BF850001
	global_load_b64 v[18:19], v0, s[6:7] scale_offset          // 00000000B14C: EE054006 00010012 00000000
	global_load_b128 v[10:13], v0, s[2:3] scale_offset         // 00000000B158: EE05C002 0001000A 00000000
	s_clause 0x1                                               // 00000000B164: BF850001
	global_load_b128 v[6:9], v[14:15], off offset:272          // 00000000B168: EE05C07C 00000006 0001100E
	global_load_b128 v[2:5], v[14:15], off offset:256          // 00000000B174: EE05C07C 00000002 0001000E
	global_load_b32 v1, v[16:17], off offset:512               // 00000000B180: EE05007C 00000001 00020010
	s_wait_xcnt 0x3                                            // 00000000B18C: BFC50003
	v_lshlrev_b32_e32 v0, 5, v0                                // 00000000B190: 30000085
	s_wait_loadcnt 0x0                                         // 00000000B194: BFC00000
	v_swmmac_f32_16x16x32_fp8_fp8 v[2:9], v[18:19], v[10:13], v1// 00000000B198: CC574002 1C061512
	s_clause 0x1                                               // 00000000B1A0: BF850001
	global_store_b128 v0, v[6:9], s[4:5] offset:16             // 00000000B1A4: EE074004 03000000 00001000
	global_store_b128 v0, v[2:5], s[4:5]                       // 00000000B1B0: EE074004 01000000 00000000
	s_endpgm                                                   // 00000000B1BC: BFB00000
	s_nop 0                                                    // 00000000B1C0: BF800000
	s_nop 0                                                    // 00000000B1C4: BF800000
	s_nop 0                                                    // 00000000B1C8: BF800000
	s_nop 0                                                    // 00000000B1CC: BF800000
	s_nop 0                                                    // 00000000B1D0: BF800000
	s_nop 0                                                    // 00000000B1D4: BF800000
	s_nop 0                                                    // 00000000B1D8: BF800000
	s_nop 0                                                    // 00000000B1DC: BF800000
	s_nop 0                                                    // 00000000B1E0: BF800000
	s_nop 0                                                    // 00000000B1E4: BF800000
	s_nop 0                                                    // 00000000B1E8: BF800000
	s_nop 0                                                    // 00000000B1EC: BF800000
	s_nop 0                                                    // 00000000B1F0: BF800000
	s_nop 0                                                    // 00000000B1F4: BF800000
	s_nop 0                                                    // 00000000B1F8: BF800000
	s_nop 0                                                    // 00000000B1FC: BF800000

000000000000b200 <swmmac_f32_16x16x32_fp8_bf8_k1>:
	s_clause 0x1                                               // 00000000B200: BF850001
	s_load_b128 s[4:7], s[0:1], 0x0                            // 00000000B204: F4004100 F8000000
	s_load_b64 s[2:3], s[0:1], 0x10                            // 00000000B20C: F4002080 F8000010
	v_dual_mov_b32 v3, 0 :: v_dual_lshlrev_b32 v2, 3, v0       // 00000000B214: CA220080 03020083
	v_mul_hi_i32_i24_e32 v7, -12, v0                           // 00000000B21C: 140E00CC
	v_mul_i32_i24_e32 v6, -12, v0                              // 00000000B220: 120C00CC
	s_wait_kmcnt 0x0                                           // 00000000B224: BFC70000
	s_delay_alu instid0(VALU_DEP_3) | instskip(SKIP_1) | instid1(VALU_DEP_1)// 00000000B228: BF8700A3
	v_add_nc_u64_e32 v[4:5], s[6:7], v[2:3]                    // 00000000B22C: 50080406
	v_lshlrev_b32_e32 v2, 4, v0                                // 00000000B230: 30040084
	v_add_nc_u64_e32 v[2:3], s[2:3], v[2:3]                    // 00000000B234: 50040402
	s_delay_alu instid0(VALU_DEP_3) | instskip(NEXT) | instid1(VALU_DEP_2)// 00000000B238: BF870113
	v_mad_co_u64_u32 v[14:15], null, v0, 24, v[4:5]            // 00000000B23C: D6FE7C0E 04113100
	v_add_nc_u64_e32 v[16:17], v[2:3], v[6:7]                  // 00000000B244: 50200D02
	s_clause 0x1                                               // 00000000B248: BF850001
	global_load_b64 v[18:19], v0, s[6:7] scale_offset          // 00000000B24C: EE054006 00010012 00000000
	global_load_b128 v[10:13], v0, s[2:3] scale_offset         // 00000000B258: EE05C002 0001000A 00000000
	s_clause 0x1                                               // 00000000B264: BF850001
	global_load_b128 v[6:9], v[14:15], off offset:272          // 00000000B268: EE05C07C 00000006 0001100E
	global_load_b128 v[2:5], v[14:15], off offset:256          // 00000000B274: EE05C07C 00000002 0001000E
	global_load_b32 v1, v[16:17], off offset:512               // 00000000B280: EE05007C 00000001 00020010
	s_wait_xcnt 0x3                                            // 00000000B28C: BFC50003
	v_lshlrev_b32_e32 v0, 5, v0                                // 00000000B290: 30000085
	s_wait_loadcnt 0x0                                         // 00000000B294: BFC00000
	v_swmmac_f32_16x16x32_fp8_bf8 v[2:9], v[18:19], v[10:13], v1 index_key:1// 00000000B298: CC584802 1C061512
	s_clause 0x1                                               // 00000000B2A0: BF850001
	global_store_b128 v0, v[6:9], s[4:5] offset:16             // 00000000B2A4: EE074004 03000000 00001000
	global_store_b128 v0, v[2:5], s[4:5]                       // 00000000B2B0: EE074004 01000000 00000000
	s_endpgm                                                   // 00000000B2BC: BFB00000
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

000000000000b300 <swmmac_f32_16x16x32_bf8_fp8_k0>:
	s_clause 0x1                                               // 00000000B300: BF850001
	s_load_b128 s[4:7], s[0:1], 0x0                            // 00000000B304: F4004100 F8000000
	s_load_b64 s[2:3], s[0:1], 0x10                            // 00000000B30C: F4002080 F8000010
	v_dual_mov_b32 v3, 0 :: v_dual_lshlrev_b32 v2, 3, v0       // 00000000B314: CA220080 03020083
	v_mul_hi_i32_i24_e32 v7, -12, v0                           // 00000000B31C: 140E00CC
	v_mul_i32_i24_e32 v6, -12, v0                              // 00000000B320: 120C00CC
	s_wait_kmcnt 0x0                                           // 00000000B324: BFC70000
	s_delay_alu instid0(VALU_DEP_3) | instskip(SKIP_1) | instid1(VALU_DEP_1)// 00000000B328: BF8700A3
	v_add_nc_u64_e32 v[4:5], s[6:7], v[2:3]                    // 00000000B32C: 50080406
	v_lshlrev_b32_e32 v2, 4, v0                                // 00000000B330: 30040084
	v_add_nc_u64_e32 v[2:3], s[2:3], v[2:3]                    // 00000000B334: 50040402
	s_delay_alu instid0(VALU_DEP_3) | instskip(NEXT) | instid1(VALU_DEP_2)// 00000000B338: BF870113
	v_mad_co_u64_u32 v[14:15], null, v0, 24, v[4:5]            // 00000000B33C: D6FE7C0E 04113100
	v_add_nc_u64_e32 v[16:17], v[2:3], v[6:7]                  // 00000000B344: 50200D02
	s_clause 0x1                                               // 00000000B348: BF850001
	global_load_b64 v[18:19], v0, s[6:7] scale_offset          // 00000000B34C: EE054006 00010012 00000000
	global_load_b128 v[10:13], v0, s[2:3] scale_offset         // 00000000B358: EE05C002 0001000A 00000000
	s_clause 0x1                                               // 00000000B364: BF850001
	global_load_b128 v[6:9], v[14:15], off offset:272          // 00000000B368: EE05C07C 00000006 0001100E
	global_load_b128 v[2:5], v[14:15], off offset:256          // 00000000B374: EE05C07C 00000002 0001000E
	global_load_b32 v1, v[16:17], off offset:512               // 00000000B380: EE05007C 00000001 00020010
	s_wait_xcnt 0x3                                            // 00000000B38C: BFC50003
	v_lshlrev_b32_e32 v0, 5, v0                                // 00000000B390: 30000085
	s_wait_loadcnt 0x0                                         // 00000000B394: BFC00000
	v_swmmac_f32_16x16x32_bf8_fp8 v[2:9], v[18:19], v[10:13], v1// 00000000B398: CC594002 1C061512
	s_clause 0x1                                               // 00000000B3A0: BF850001
	global_store_b128 v0, v[6:9], s[4:5] offset:16             // 00000000B3A4: EE074004 03000000 00001000
	global_store_b128 v0, v[2:5], s[4:5]                       // 00000000B3B0: EE074004 01000000 00000000
	s_endpgm                                                   // 00000000B3BC: BFB00000
	s_nop 0                                                    // 00000000B3C0: BF800000
	s_nop 0                                                    // 00000000B3C4: BF800000
	s_nop 0                                                    // 00000000B3C8: BF800000
	s_nop 0                                                    // 00000000B3CC: BF800000
	s_nop 0                                                    // 00000000B3D0: BF800000
	s_nop 0                                                    // 00000000B3D4: BF800000
	s_nop 0                                                    // 00000000B3D8: BF800000
	s_nop 0                                                    // 00000000B3DC: BF800000
	s_nop 0                                                    // 00000000B3E0: BF800000
	s_nop 0                                                    // 00000000B3E4: BF800000
	s_nop 0                                                    // 00000000B3E8: BF800000
	s_nop 0                                                    // 00000000B3EC: BF800000
	s_nop 0                                                    // 00000000B3F0: BF800000
	s_nop 0                                                    // 00000000B3F4: BF800000
	s_nop 0                                                    // 00000000B3F8: BF800000
	s_nop 0                                                    // 00000000B3FC: BF800000

000000000000b400 <swmmac_f32_16x16x32_bf8_bf8_k1>:
	s_clause 0x1                                               // 00000000B400: BF850001
	s_load_b128 s[4:7], s[0:1], 0x0                            // 00000000B404: F4004100 F8000000
	s_load_b64 s[2:3], s[0:1], 0x10                            // 00000000B40C: F4002080 F8000010
	v_dual_mov_b32 v3, 0 :: v_dual_lshlrev_b32 v2, 3, v0       // 00000000B414: CA220080 03020083
	v_mul_hi_i32_i24_e32 v7, -12, v0                           // 00000000B41C: 140E00CC
	v_mul_i32_i24_e32 v6, -12, v0                              // 00000000B420: 120C00CC
	s_wait_kmcnt 0x0                                           // 00000000B424: BFC70000
	s_delay_alu instid0(VALU_DEP_3) | instskip(SKIP_1) | instid1(VALU_DEP_1)// 00000000B428: BF8700A3
	v_add_nc_u64_e32 v[4:5], s[6:7], v[2:3]                    // 00000000B42C: 50080406
	v_lshlrev_b32_e32 v2, 4, v0                                // 00000000B430: 30040084
	v_add_nc_u64_e32 v[2:3], s[2:3], v[2:3]                    // 00000000B434: 50040402
	s_delay_alu instid0(VALU_DEP_3) | instskip(NEXT) | instid1(VALU_DEP_2)// 00000000B438: BF870113
	v_mad_co_u64_u32 v[14:15], null, v0, 24, v[4:5]            // 00000000B43C: D6FE7C0E 04113100
	v_add_nc_u64_e32 v[16:17], v[2:3], v[6:7]                  // 00000000B444: 50200D02
	s_clause 0x1                                               // 00000000B448: BF850001
	global_load_b64 v[18:19], v0, s[6:7] scale_offset          // 00000000B44C: EE054006 00010012 00000000
	global_load_b128 v[10:13], v0, s[2:3] scale_offset         // 00000000B458: EE05C002 0001000A 00000000
	s_clause 0x1                                               // 00000000B464: BF850001
	global_load_b128 v[6:9], v[14:15], off offset:272          // 00000000B468: EE05C07C 00000006 0001100E
	global_load_b128 v[2:5], v[14:15], off offset:256          // 00000000B474: EE05C07C 00000002 0001000E
	global_load_b32 v1, v[16:17], off offset:512               // 00000000B480: EE05007C 00000001 00020010
	s_wait_xcnt 0x3                                            // 00000000B48C: BFC50003
	v_lshlrev_b32_e32 v0, 5, v0                                // 00000000B490: 30000085
	s_wait_loadcnt 0x0                                         // 00000000B494: BFC00000
	v_swmmac_f32_16x16x32_bf8_bf8 v[2:9], v[18:19], v[10:13], v1 index_key:1// 00000000B498: CC5A4802 1C061512
	s_clause 0x1                                               // 00000000B4A0: BF850001
	global_store_b128 v0, v[6:9], s[4:5] offset:16             // 00000000B4A4: EE074004 03000000 00001000
	global_store_b128 v0, v[2:5], s[4:5]                       // 00000000B4B0: EE074004 01000000 00000000
	s_endpgm                                                   // 00000000B4BC: BFB00000
	s_nop 0                                                    // 00000000B4C0: BF800000
	s_nop 0                                                    // 00000000B4C4: BF800000
	s_nop 0                                                    // 00000000B4C8: BF800000
	s_nop 0                                                    // 00000000B4CC: BF800000
	s_nop 0                                                    // 00000000B4D0: BF800000
	s_nop 0                                                    // 00000000B4D4: BF800000
	s_nop 0                                                    // 00000000B4D8: BF800000
	s_nop 0                                                    // 00000000B4DC: BF800000
	s_nop 0                                                    // 00000000B4E0: BF800000
	s_nop 0                                                    // 00000000B4E4: BF800000
	s_nop 0                                                    // 00000000B4E8: BF800000
	s_nop 0                                                    // 00000000B4EC: BF800000
	s_nop 0                                                    // 00000000B4F0: BF800000
	s_nop 0                                                    // 00000000B4F4: BF800000
	s_nop 0                                                    // 00000000B4F8: BF800000
	s_nop 0                                                    // 00000000B4FC: BF800000

000000000000b500 <swmmac_f32_16x16x64_f16_k1>:
	s_clause 0x1                                               // 00000000B500: BF850001
	s_load_b64 s[2:3], s[0:1], 0x10                            // 00000000B504: F4002080 F8000010
	s_load_b128 s[4:7], s[0:1], 0x0                            // 00000000B50C: F4004100 F8000000
	v_dual_mov_b32 v33, 0 :: v_dual_lshlrev_b32 v32, 6, v0     // 00000000B514: CA220080 21200086
	v_lshlrev_b32_e32 v36, 5, v0                               // 00000000B51C: 30480085
	v_mul_hi_i32_i24_e32 v1, 0xffffffc4, v0                    // 00000000B520: 140200FF FFFFFFC4
	v_mul_i32_i24_e32 v0, 0xffffffc4, v0                       // 00000000B528: 120000FF FFFFFFC4
	s_wait_kmcnt 0x0                                           // 00000000B530: BFC70000
	s_clause 0x1                                               // 00000000B534: BF850001
	global_load_b128 v[20:23], v36, s[6:7] offset:16           // 00000000B538: EE05C006 00000014 00001024
	global_load_b128 v[16:19], v36, s[6:7]                     // 00000000B544: EE05C006 00000010 00000024
	v_add_nc_u64_e32 v[2:3], s[2:3], v[32:33]                  // 00000000B550: 50044002
	s_delay_alu instid0(VALU_DEP_1)                            // 00000000B554: BF870001
	v_add_nc_u64_e32 v[34:35], v[2:3], v[0:1]                  // 00000000B558: 50440102
	s_clause 0x1                                               // 00000000B55C: BF850001
	global_load_b128 v[28:31], v36, s[6:7] offset:1040         // 00000000B560: EE05C006 0000001C 00041024
	global_load_b128 v[24:27], v36, s[6:7] offset:1024         // 00000000B56C: EE05C006 00000018 00040024
	s_clause 0x4                                               // 00000000B578: BF850004
	global_load_b128 v[12:15], v32, s[2:3] offset:48           // 00000000B57C: EE05C002 0000000C 00003020
	global_load_b128 v[8:11], v32, s[2:3] offset:32            // 00000000B588: EE05C002 00000008 00002020
	global_load_b128 v[4:7], v32, s[2:3] offset:16             // 00000000B594: EE05C002 00000004 00001020
	global_load_b128 v[0:3], v32, s[2:3]                       // 00000000B5A0: EE05C002 00000000 00000020
	global_load_b32 v33, v[34:35], off offset:2048             // 00000000B5AC: EE05007C 00000021 00080022
	s_wait_loadcnt 0x0                                         // 00000000B5B8: BFC00000
	v_swmmac_f32_16x16x64_f16 v[24:31], v[16:23], v[0:15], v33 index_key:1// 00000000B5BC: CC650818 1C860110
	s_clause 0x1                                               // 00000000B5C4: BF850001
	global_store_b128 v36, v[28:31], s[4:5] offset:16          // 00000000B5C8: EE074004 0E000000 00001024
	global_store_b128 v36, v[24:27], s[4:5]                    // 00000000B5D4: EE074004 0C000000 00000024
	s_endpgm                                                   // 00000000B5E0: BFB00000
	s_nop 0                                                    // 00000000B5E4: BF800000
	s_nop 0                                                    // 00000000B5E8: BF800000
	s_nop 0                                                    // 00000000B5EC: BF800000
	s_nop 0                                                    // 00000000B5F0: BF800000
	s_nop 0                                                    // 00000000B5F4: BF800000
	s_nop 0                                                    // 00000000B5F8: BF800000
	s_nop 0                                                    // 00000000B5FC: BF800000

000000000000b600 <swmmac_f32_16x16x64_f16_k1_negl>:
	s_clause 0x1                                               // 00000000B600: BF850001
	s_load_b64 s[2:3], s[0:1], 0x10                            // 00000000B604: F4002080 F8000010
	s_load_b128 s[4:7], s[0:1], 0x0                            // 00000000B60C: F4004100 F8000000
	v_dual_mov_b32 v33, 0 :: v_dual_lshlrev_b32 v32, 6, v0     // 00000000B614: CA220080 21200086
	v_lshlrev_b32_e32 v36, 5, v0                               // 00000000B61C: 30480085
	v_mul_hi_i32_i24_e32 v1, 0xffffffc4, v0                    // 00000000B620: 140200FF FFFFFFC4
	v_mul_i32_i24_e32 v0, 0xffffffc4, v0                       // 00000000B628: 120000FF FFFFFFC4
	s_wait_kmcnt 0x0                                           // 00000000B630: BFC70000
	s_clause 0x1                                               // 00000000B634: BF850001
	global_load_b128 v[20:23], v36, s[6:7] offset:16           // 00000000B638: EE05C006 00000014 00001024
	global_load_b128 v[16:19], v36, s[6:7]                     // 00000000B644: EE05C006 00000010 00000024
	v_add_nc_u64_e32 v[2:3], s[2:3], v[32:33]                  // 00000000B650: 50044002
	s_delay_alu instid0(VALU_DEP_1)                            // 00000000B654: BF870001
	v_add_nc_u64_e32 v[34:35], v[2:3], v[0:1]                  // 00000000B658: 50440102
	s_clause 0x1                                               // 00000000B65C: BF850001
	global_load_b128 v[28:31], v36, s[6:7] offset:1040         // 00000000B660: EE05C006 0000001C 00041024
	global_load_b128 v[24:27], v36, s[6:7] offset:1024         // 00000000B66C: EE05C006 00000018 00040024
	s_clause 0x4                                               // 00000000B678: BF850004
	global_load_b128 v[12:15], v32, s[2:3] offset:48           // 00000000B67C: EE05C002 0000000C 00003020
	global_load_b128 v[8:11], v32, s[2:3] offset:32            // 00000000B688: EE05C002 00000008 00002020
	global_load_b128 v[4:7], v32, s[2:3] offset:16             // 00000000B694: EE05C002 00000004 00001020
	global_load_b128 v[0:3], v32, s[2:3]                       // 00000000B6A0: EE05C002 00000000 00000020
	global_load_b32 v33, v[34:35], off offset:2048             // 00000000B6AC: EE05007C 00000021 00080022
	s_wait_loadcnt 0x0                                         // 00000000B6B8: BFC00000
	v_swmmac_f32_16x16x64_f16 v[24:31], v[16:23], v[0:15], v33 index_key:1 neg_lo:[1,0,0]// 00000000B6BC: CC650818 3C860110
	s_clause 0x1                                               // 00000000B6C4: BF850001
	global_store_b128 v36, v[28:31], s[4:5] offset:16          // 00000000B6C8: EE074004 0E000000 00001024
	global_store_b128 v36, v[24:27], s[4:5]                    // 00000000B6D4: EE074004 0C000000 00000024
	s_endpgm                                                   // 00000000B6E0: BFB00000
	s_nop 0                                                    // 00000000B6E4: BF800000
	s_nop 0                                                    // 00000000B6E8: BF800000
	s_nop 0                                                    // 00000000B6EC: BF800000
	s_nop 0                                                    // 00000000B6F0: BF800000
	s_nop 0                                                    // 00000000B6F4: BF800000
	s_nop 0                                                    // 00000000B6F8: BF800000
	s_nop 0                                                    // 00000000B6FC: BF800000

000000000000b700 <swmmac_f32_16x16x64_f16_k1_negh>:
	s_clause 0x1                                               // 00000000B700: BF850001
	s_load_b64 s[2:3], s[0:1], 0x10                            // 00000000B704: F4002080 F8000010
	s_load_b128 s[4:7], s[0:1], 0x0                            // 00000000B70C: F4004100 F8000000
	v_dual_mov_b32 v33, 0 :: v_dual_lshlrev_b32 v32, 6, v0     // 00000000B714: CA220080 21200086
	v_lshlrev_b32_e32 v36, 5, v0                               // 00000000B71C: 30480085
	v_mul_hi_i32_i24_e32 v1, 0xffffffc4, v0                    // 00000000B720: 140200FF FFFFFFC4
	v_mul_i32_i24_e32 v0, 0xffffffc4, v0                       // 00000000B728: 120000FF FFFFFFC4
	s_wait_kmcnt 0x0                                           // 00000000B730: BFC70000
	s_clause 0x1                                               // 00000000B734: BF850001
	global_load_b128 v[20:23], v36, s[6:7] offset:16           // 00000000B738: EE05C006 00000014 00001024
	global_load_b128 v[16:19], v36, s[6:7]                     // 00000000B744: EE05C006 00000010 00000024
	v_add_nc_u64_e32 v[2:3], s[2:3], v[32:33]                  // 00000000B750: 50044002
	s_delay_alu instid0(VALU_DEP_1)                            // 00000000B754: BF870001
	v_add_nc_u64_e32 v[34:35], v[2:3], v[0:1]                  // 00000000B758: 50440102
	s_clause 0x1                                               // 00000000B75C: BF850001
	global_load_b128 v[28:31], v36, s[6:7] offset:1040         // 00000000B760: EE05C006 0000001C 00041024
	global_load_b128 v[24:27], v36, s[6:7] offset:1024         // 00000000B76C: EE05C006 00000018 00040024
	s_clause 0x4                                               // 00000000B778: BF850004
	global_load_b128 v[12:15], v32, s[2:3] offset:48           // 00000000B77C: EE05C002 0000000C 00003020
	global_load_b128 v[8:11], v32, s[2:3] offset:32            // 00000000B788: EE05C002 00000008 00002020
	global_load_b128 v[4:7], v32, s[2:3] offset:16             // 00000000B794: EE05C002 00000004 00001020
	global_load_b128 v[0:3], v32, s[2:3]                       // 00000000B7A0: EE05C002 00000000 00000020
	global_load_b32 v33, v[34:35], off offset:2048             // 00000000B7AC: EE05007C 00000021 00080022
	s_wait_loadcnt 0x0                                         // 00000000B7B8: BFC00000
	v_swmmac_f32_16x16x64_f16 v[24:31], v[16:23], v[0:15], v33 index_key:1 neg_hi:[1,0,0]// 00000000B7BC: CC650918 1C860110
	s_clause 0x1                                               // 00000000B7C4: BF850001
	global_store_b128 v36, v[28:31], s[4:5] offset:16          // 00000000B7C8: EE074004 0E000000 00001024
	global_store_b128 v36, v[24:27], s[4:5]                    // 00000000B7D4: EE074004 0C000000 00000024
	s_endpgm                                                   // 00000000B7E0: BFB00000
	s_nop 0                                                    // 00000000B7E4: BF800000
	s_nop 0                                                    // 00000000B7E8: BF800000
	s_nop 0                                                    // 00000000B7EC: BF800000
	s_nop 0                                                    // 00000000B7F0: BF800000
	s_nop 0                                                    // 00000000B7F4: BF800000
	s_nop 0                                                    // 00000000B7F8: BF800000
	s_nop 0                                                    // 00000000B7FC: BF800000

000000000000b800 <swmmac_f32_16x16x128_fp8_fp8_k1>:
	s_clause 0x1                                               // 00000000B800: BF850001
	s_load_b64 s[2:3], s[0:1], 0x10                            // 00000000B804: F4002080 F8000010
	s_load_b128 s[4:7], s[0:1], 0x0                            // 00000000B80C: F4004100 F8000000
	v_dual_mov_b32 v33, 0 :: v_dual_lshlrev_b32 v32, 6, v0     // 00000000B814: CA220080 21200086
	v_lshlrev_b32_e32 v38, 5, v0                               // 00000000B81C: 304C0085
	v_mul_hi_i32_i24_e32 v1, 0xffffffc8, v0                    // 00000000B820: 140200FF FFFFFFC8
	v_mul_i32_i24_e32 v0, 0xffffffc8, v0                       // 00000000B828: 120000FF FFFFFFC8
	s_wait_kmcnt 0x0                                           // 00000000B830: BFC70000
	s_clause 0x1                                               // 00000000B834: BF850001
	global_load_b128 v[20:23], v38, s[6:7] offset:16           // 00000000B838: EE05C006 00000014 00001026
	global_load_b128 v[16:19], v38, s[6:7]                     // 00000000B844: EE05C006 00000010 00000026
	v_add_nc_u64_e32 v[2:3], s[2:3], v[32:33]                  // 00000000B850: 50044002
	s_delay_alu instid0(VALU_DEP_1)                            // 00000000B854: BF870001
	v_add_nc_u64_e32 v[34:35], v[2:3], v[0:1]                  // 00000000B858: 50440102
	s_clause 0x1                                               // 00000000B85C: BF850001
	global_load_b128 v[28:31], v38, s[6:7] offset:1040         // 00000000B860: EE05C006 0000001C 00041026
	global_load_b128 v[24:27], v38, s[6:7] offset:1024         // 00000000B86C: EE05C006 00000018 00040026
	s_clause 0x4                                               // 00000000B878: BF850004
	global_load_b128 v[12:15], v32, s[2:3] offset:48           // 00000000B87C: EE05C002 0000000C 00003020
	global_load_b128 v[8:11], v32, s[2:3] offset:32            // 00000000B888: EE05C002 00000008 00002020
	global_load_b128 v[4:7], v32, s[2:3] offset:16             // 00000000B894: EE05C002 00000004 00001020
	global_load_b128 v[0:3], v32, s[2:3]                       // 00000000B8A0: EE05C002 00000000 00000020
	global_load_b64 v[36:37], v[34:35], off offset:2048        // 00000000B8AC: EE05407C 00000024 00080022
	s_wait_loadcnt 0x0                                         // 00000000B8B8: BFC00000
	v_swmmac_f32_16x16x128_fp8_fp8 v[24:31], v[16:23], v[0:15], v[36:37] index_key:1// 00000000B8BC: CC730818 1C920110
	s_clause 0x1                                               // 00000000B8C4: BF850001
	global_store_b128 v38, v[28:31], s[4:5] offset:16          // 00000000B8C8: EE074004 0E000000 00001026
	global_store_b128 v38, v[24:27], s[4:5]                    // 00000000B8D4: EE074004 0C000000 00000026
	s_endpgm                                                   // 00000000B8E0: BFB00000
	s_nop 0                                                    // 00000000B8E4: BF800000
	s_nop 0                                                    // 00000000B8E8: BF800000
	s_nop 0                                                    // 00000000B8EC: BF800000
	s_nop 0                                                    // 00000000B8F0: BF800000
	s_nop 0                                                    // 00000000B8F4: BF800000
	s_nop 0                                                    // 00000000B8F8: BF800000
	s_nop 0                                                    // 00000000B8FC: BF800000

000000000000b900 <wmma_f8f6f4_b_fmt7>:
	s_load_b128 s[4:7], s[0:1], 0x0                            // 00000000B900: F4004100 F8000000
	v_dual_mov_b32 v41, 0 :: v_dual_lshlrev_b32 v42, 5, v0     // 00000000B908: CA220080 292A0085
	s_wait_xcnt 0x0                                            // 00000000B910: BFC50000
	s_load_b64 s[0:1], s[0:1], 0x10                            // 00000000B914: F4002000 F8000010
	v_lshlrev_b32_e32 v40, 6, v0                               // 00000000B91C: 30500086
	s_wait_kmcnt 0x0                                           // 00000000B920: BFC70000
	s_clause 0x1                                               // 00000000B924: BF850001
	global_load_b128 v[12:15], v40, s[6:7] offset:48           // 00000000B928: EE05C006 0000000C 00003028
	global_load_b128 v[8:11], v40, s[6:7] offset:32            // 00000000B934: EE05C006 00000008 00002028
	v_mov_b32_e32 v43, v41                                     // 00000000B940: 7E560329
	v_add_nc_u64_e32 v[2:3], s[6:7], v[40:41]                  // 00000000B944: 50045006
	s_delay_alu instid0(VALU_DEP_2) | instskip(NEXT) | instid1(VALU_DEP_1)// 00000000B948: BF870092
	v_sub_nc_u64_e32 v[0:1], 0, v[42:43]                       // 00000000B94C: 52005480
	v_add_nc_u64_e32 v[44:45], v[2:3], v[0:1]                  // 00000000B950: 50580102
	s_clause 0x5                                               // 00000000B954: BF850005
	global_load_b128 v[4:7], v40, s[6:7] offset:16             // 00000000B958: EE05C006 00000004 00001028
	global_load_b128 v[0:3], v40, s[6:7]                       // 00000000B964: EE05C006 00000000 00000028
	global_load_b128 v[28:31], v40, s[0:1] offset:48           // 00000000B970: EE05C000 0000001C 00003028
	global_load_b128 v[24:27], v40, s[0:1] offset:32           // 00000000B97C: EE05C000 00000018 00002028
	global_load_b128 v[20:23], v40, s[0:1] offset:16           // 00000000B988: EE05C000 00000014 00001028
	global_load_b128 v[16:19], v40, s[0:1]                     // 00000000B994: EE05C000 00000010 00000028
	s_clause 0x1                                               // 00000000B9A0: BF850001
	global_load_b128 v[36:39], v[44:45], off offset:2064       // 00000000B9A4: EE05C07C 00000024 0008102C
	global_load_b128 v[32:35], v[44:45], off offset:2048       // 00000000B9B0: EE05C07C 00000020 0008002C
	s_wait_loadcnt 0x0                                         // 00000000B9BC: BFC00000
	v_wmma_f32_16x16x128_f8f6f4 v[32:39], v[0:15], v[16:31], v[32:39] matrix_b_fmt:7// 00000000B9C0: CC334020 1C822100
	s_clause 0x1                                               // 00000000B9C8: BF850001
	global_store_b128 v42, v[36:39], s[4:5] offset:16          // 00000000B9CC: EE074004 12000000 0000102A
	global_store_b128 v42, v[32:35], s[4:5]                    // 00000000B9D8: EE074004 10000000 0000002A
	s_endpgm                                                   // 00000000B9E4: BFB00000
	s_nop 0                                                    // 00000000B9E8: BF800000
	s_nop 0                                                    // 00000000B9EC: BF800000
	s_nop 0                                                    // 00000000B9F0: BF800000
	s_nop 0                                                    // 00000000B9F4: BF800000
	s_nop 0                                                    // 00000000B9F8: BF800000
	s_nop 0                                                    // 00000000B9FC: BF800000

000000000000ba00 <wmma_scale16_fp8_fp8_e8m0>:
	s_clause 0x1                                               // 00000000BA00: BF850001
	s_load_b128 s[4:7], s[0:1], 0x0                            // 00000000BA04: F4004100 F8000000
	s_load_b64 s[2:3], s[0:1], 0x10                            // 00000000BA0C: F4002080 F8000010
	v_dual_lshlrev_b32 v1, 6, v0 :: v_dual_lshlrev_b32 v46, 5, v0// 00000000BA14: CF451086 00000085 2E000001
	s_wait_kmcnt 0x0                                           // 00000000BA20: BFC70000
	s_clause 0x5                                               // 00000000BA24: BF850005
	global_load_b128 v[14:17], v1, s[6:7] offset:48            // 00000000BA28: EE05C006 0000000E 00003001
	global_load_b128 v[10:13], v1, s[6:7] offset:32            // 00000000BA34: EE05C006 0000000A 00002001
	global_load_b128 v[6:9], v1, s[6:7] offset:16              // 00000000BA40: EE05C006 00000006 00001001
	global_load_b128 v[2:5], v1, s[6:7]                        // 00000000BA4C: EE05C006 00000002 00000001
	global_load_b128 v[38:41], v46, s[6:7] offset:2064         // 00000000BA58: EE05C006 00000026 0008102E
	global_load_b128 v[34:37], v46, s[6:7] offset:2048         // 00000000BA64: EE05C006 00000022 0008002E
	s_clause 0x3                                               // 00000000BA70: BF850003
	global_load_b128 v[30:33], v1, s[2:3] offset:48            // 00000000BA74: EE05C002 0000001E 00003001
	global_load_b128 v[26:29], v1, s[2:3] offset:32            // 00000000BA80: EE05C002 0000001A 00002001
	global_load_b128 v[22:25], v1, s[2:3] offset:16            // 00000000BA8C: EE05C002 00000016 00001001
	global_load_b128 v[18:21], v1, s[2:3]                      // 00000000BA98: EE05C002 00000012 00000001
	s_clause 0x1                                               // 00000000BAA4: BF850001
	global_load_b64 v[42:43], v0, s[6:7] offset:3072 scale_offset// 00000000BAA8: EE054006 0001002A 000C0000
	global_load_b64 v[44:45], v0, s[2:3] offset:2048 scale_offset// 00000000BAB4: EE054002 0001002C 00080000
	s_wait_loadcnt 0x0                                         // 00000000BAC0: BFC00000
	v_wmma_scale16_f32_16x16x128_f8f6f4 v[34:41], v[2:17], v[18:33], v[34:41], v[42:43], v[44:45]// 00000000BAC4: CC3A0000 0002592A CC330022 048A2502
	s_clause 0x1                                               // 00000000BAD4: BF850001
	global_store_b128 v46, v[38:41], s[4:5] offset:16          // 00000000BAD8: EE074004 13000000 0000102E
	global_store_b128 v46, v[34:37], s[4:5]                    // 00000000BAE4: EE074004 11000000 0000002E
	s_endpgm                                                   // 00000000BAF0: BFB00000
	s_nop 0                                                    // 00000000BAF4: BF800000
	s_nop 0                                                    // 00000000BAF8: BF800000
	s_nop 0                                                    // 00000000BAFC: BF800000

000000000000bb00 <wmma_scale_fp6_fp8_e8m0>:
	s_clause 0x1                                               // 00000000BB00: BF850001
	s_load_b128 s[4:7], s[0:1], 0x0                            // 00000000BB04: F4004100 F8000000
	s_load_b64 s[2:3], s[0:1], 0x10                            // 00000000BB0C: F4002080 F8000010
	v_dual_lshlrev_b32 v36, 6, v0 :: v_dual_lshlrev_b32 v37, 5, v0// 00000000BB14: CF451086 00000085 25000024
	v_lshlrev_b32_e32 v38, 3, v0                               // 00000000BB20: 304C0083
	s_wait_kmcnt 0x0                                           // 00000000BB24: BFC70000
	s_clause 0x3                                               // 00000000BB28: BF850003
	global_load_b128 v[20:23], v36, s[6:7] offset:16           // 00000000BB2C: EE05C006 00000014 00001024
	global_load_b128 v[16:19], v36, s[6:7]                     // 00000000BB38: EE05C006 00000010 00000024
	global_load_b128 v[32:35], v37, s[6:7] offset:2064         // 00000000BB44: EE05C006 00000020 00081025
	global_load_b128 v[28:31], v37, s[6:7] offset:2048         // 00000000BB50: EE05C006 0000001C 00080025
	s_clause 0x4                                               // 00000000BB5C: BF850004
	global_load_b128 v[12:15], v36, s[2:3] offset:48           // 00000000BB60: EE05C002 0000000C 00003024
	global_load_b128 v[8:11], v36, s[2:3] offset:32            // 00000000BB6C: EE05C002 00000008 00002024
	global_load_b128 v[4:7], v36, s[2:3] offset:16             // 00000000BB78: EE05C002 00000004 00001024
	global_load_b128 v[24:27], v36, s[6:7] offset:32           // 00000000BB84: EE05C006 00000018 00002024
	global_load_b128 v[0:3], v36, s[2:3]                       // 00000000BB90: EE05C002 00000000 00000024
	s_clause 0x1                                               // 00000000BB9C: BF850001
	global_load_b32 v39, v38, s[6:7] offset:3072               // 00000000BBA0: EE050006 00000027 000C0026
	global_load_b32 v40, v38, s[2:3] offset:2048               // 00000000BBAC: EE050002 00000028 00080026
	s_wait_loadcnt 0x0                                         // 00000000BBB8: BFC00000
	v_wmma_scale_f32_16x16x128_f8f6f4 v[28:35], v[16:27], v[0:15], v[28:35], v39, v40 matrix_a_fmt:MATRIX_FMT_FP6// 00000000BBBC: CC350000 00025127 CC33101C 04720110
	s_clause 0x1                                               // 00000000BBCC: BF850001
	global_store_b128 v37, v[32:35], s[4:5] offset:16          // 00000000BBD0: EE074004 10000000 00001025
	global_store_b128 v37, v[28:31], s[4:5]                    // 00000000BBDC: EE074004 0E000000 00000025
	s_endpgm                                                   // 00000000BBE8: BFB00000
	s_nop 0                                                    // 00000000BBEC: BF800000
	s_nop 0                                                    // 00000000BBF0: BF800000
	s_nop 0                                                    // 00000000BBF4: BF800000
	s_nop 0                                                    // 00000000BBF8: BF800000
	s_nop 0                                                    // 00000000BBFC: BF800000

000000000000bc00 <wmma_scale_fp4_fp4_e5m3>:
	s_clause 0x1                                               // 00000000BC00: BF850001
	s_load_b128 s[4:7], s[0:1], 0x0                            // 00000000BC04: F4004100 F8000000
	s_load_b64 s[2:3], s[0:1], 0x10                            // 00000000BC0C: F4002080 F8000010
	v_dual_lshlrev_b32 v24, 6, v0 :: v_dual_lshlrev_b32 v25, 5, v0// 00000000BC14: CF451086 00000085 19000018
	v_lshlrev_b32_e32 v26, 3, v0                               // 00000000BC20: 30340083
	s_wait_kmcnt 0x0                                           // 00000000BC24: BFC70000
	s_clause 0x3                                               // 00000000BC28: BF850003
	global_load_b128 v[4:7], v24, s[6:7] offset:16             // 00000000BC2C: EE05C006 00000004 00001018
	global_load_b128 v[0:3], v24, s[6:7]                       // 00000000BC38: EE05C006 00000000 00000018
	global_load_b128 v[12:15], v25, s[6:7] offset:2064         // 00000000BC44: EE05C006 0000000C 00081019
	global_load_b128 v[8:11], v25, s[6:7] offset:2048          // 00000000BC50: EE05C006 00000008 00080019
	s_clause 0x1                                               // 00000000BC5C: BF850001
	global_load_b128 v[20:23], v24, s[2:3] offset:16           // 00000000BC60: EE05C002 00000014 00001018
	global_load_b128 v[16:19], v24, s[2:3]                     // 00000000BC6C: EE05C002 00000010 00000018
	s_clause 0x1                                               // 00000000BC78: BF850001
	global_load_b32 v27, v26, s[6:7] offset:3072               // 00000000BC7C: EE050006 0000001B 000C001A
	global_load_b32 v28, v26, s[2:3] offset:2048               // 00000000BC88: EE050002 0000001C 0008001A
	s_wait_loadcnt 0x0                                         // 00000000BC94: BFC00000
	v_wmma_scale_f32_16x16x128_f8f6f4 v[8:15], v[0:7], v[16:23], v[8:15], v27, v28 matrix_a_fmt:MATRIX_FMT_FP4 matrix_b_fmt:MATRIX_FMT_FP4 matrix_a_scale_fmt:MATRIX_SCALE_FMT_E5M3 matrix_b_scale_fmt:MATRIX_SCALE_FMT_E5M3// 00000000BC98: CC350100 2002391B CC336008 04222100
	s_clause 0x1                                               // 00000000BCA8: BF850001
	global_store_b128 v25, v[12:15], s[4:5] offset:16          // 00000000BCAC: EE074004 06000000 00001019
	global_store_b128 v25, v[8:11], s[4:5]                     // 00000000BCB8: EE074004 04000000 00000019
	s_endpgm                                                   // 00000000BCC4: BFB00000
	s_nop 0                                                    // 00000000BCC8: BF800000
	s_nop 0                                                    // 00000000BCCC: BF800000
	s_nop 0                                                    // 00000000BCD0: BF800000
	s_nop 0                                                    // 00000000BCD4: BF800000
	s_nop 0                                                    // 00000000BCD8: BF800000
	s_nop 0                                                    // 00000000BCDC: BF800000
	s_nop 0                                                    // 00000000BCE0: BF800000
	s_nop 0                                                    // 00000000BCE4: BF800000
	s_nop 0                                                    // 00000000BCE8: BF800000
	s_nop 0                                                    // 00000000BCEC: BF800000
	s_nop 0                                                    // 00000000BCF0: BF800000
	s_nop 0                                                    // 00000000BCF4: BF800000
	s_nop 0                                                    // 00000000BCF8: BF800000
	s_nop 0                                                    // 00000000BCFC: BF800000

000000000000bd00 <wmma_scale16_fp4_fp4_e4m3>:
	s_clause 0x1                                               // 00000000BD00: BF850001
	s_load_b128 s[4:7], s[0:1], 0x0                            // 00000000BD04: F4004100 F8000000
	s_load_b64 s[2:3], s[0:1], 0x10                            // 00000000BD0C: F4002080 F8000010
	v_dual_lshlrev_b32 v1, 6, v0 :: v_dual_lshlrev_b32 v30, 5, v0// 00000000BD14: CF451086 00000085 1E000001
	s_wait_kmcnt 0x0                                           // 00000000BD20: BFC70000
	s_clause 0x3                                               // 00000000BD24: BF850003
	global_load_b128 v[6:9], v1, s[6:7] offset:16              // 00000000BD28: EE05C006 00000006 00001001
	global_load_b128 v[2:5], v1, s[6:7]                        // 00000000BD34: EE05C006 00000002 00000001
	global_load_b128 v[14:17], v30, s[6:7] offset:2064         // 00000000BD40: EE05C006 0000000E 0008101E
	global_load_b128 v[10:13], v30, s[6:7] offset:2048         // 00000000BD4C: EE05C006 0000000A 0008001E
	s_clause 0x1                                               // 00000000BD58: BF850001
	global_load_b128 v[22:25], v1, s[2:3] offset:16            // 00000000BD5C: EE05C002 00000016 00001001
	global_load_b128 v[18:21], v1, s[2:3]                      // 00000000BD68: EE05C002 00000012 00000001
	s_clause 0x1                                               // 00000000BD74: BF850001
	global_load_b64 v[26:27], v0, s[6:7] offset:3072 scale_offset// 00000000BD78: EE054006 0001001A 000C0000
	global_load_b64 v[28:29], v0, s[2:3] offset:2048 scale_offset// 00000000BD84: EE054002 0001001C 00080000
	s_wait_loadcnt 0x0                                         // 00000000BD90: BFC00000
	v_wmma_scale16_f32_16x16x128_f8f6f4 v[10:17], v[2:9], v[18:25], v[10:17], v[26:27], v[28:29] matrix_a_fmt:MATRIX_FMT_FP4 matrix_b_fmt:MATRIX_FMT_FP4 matrix_a_scale_fmt:MATRIX_SCALE_FMT_E4M3 matrix_b_scale_fmt:MATRIX_SCALE_FMT_E4M3// 00000000BD94: CC3A0200 4002391A CC33600A 042A2502
	s_clause 0x1                                               // 00000000BDA4: BF850001
	global_store_b128 v30, v[14:17], s[4:5] offset:16          // 00000000BDA8: EE074004 07000000 0000101E
	global_store_b128 v30, v[10:13], s[4:5]                    // 00000000BDB4: EE074004 05000000 0000001E
	s_endpgm                                                   // 00000000BDC0: BFB00000

000000000000bdc4 <_Z3fibj>:
	s_wait_loadcnt_dscnt 0x0                                   // 00000000BDC4: BFC80000
	s_wait_kmcnt 0x0                                           // 00000000BDC8: BFC70000
	s_mov_b32 s0, s33                                          // 00000000BDCC: BE800021
	s_mov_b32 s33, s32                                         // 00000000BDD0: BEA10020
	s_or_saveexec_b32 s1, -1                                   // 00000000BDD4: BE8122C1
	scratch_store_b32 off, v44, s33 offset:48                  // 00000000BDD8: ED068021 16000000 00003000
	s_wait_xcnt 0x0                                            // 00000000BDE4: BFC50000
	s_mov_b32 exec_lo, s1                                      // 00000000BDE8: BEFE0001
	v_writelane_b32 v44, s0, 5                                 // 00000000BDEC: D761002C 00010A00
	s_add_co_i32 s32, s32, 64                                  // 00000000BDF4: 8120C020
	s_clause 0x3                                               // 00000000BDF8: BF850003
	scratch_store_b32 off, v40, s33 offset:12                  // 00000000BDFC: ED068021 14000000 00000C00
	scratch_store_b32 off, v41, s33 offset:8                   // 00000000BE08: ED068021 14800000 00000800
	scratch_store_b32 off, v42, s33 offset:4                   // 00000000BE14: ED068021 15000000 00000400
	scratch_store_b32 off, v43, s33                            // 00000000BE20: ED068021 15800000 00000000
	v_writelane_b32 v44, s34, 0                                // 00000000BE2C: D761002C 00010022
	v_writelane_b32 v44, s36, 1                                // 00000000BE34: D761002C 00010224
	v_writelane_b32 v44, s37, 2                                // 00000000BE3C: D761002C 00010425
	v_writelane_b32 v44, s30, 3                                // 00000000BE44: D761002C 0001061E
	v_writelane_b32 v44, s31, 4                                // 00000000BE4C: D761002C 0001081F
	v_mbcnt_lo_u32_b32 v1, -1, 0                               // 00000000BE54: D71F0001 000100C1
	s_add_co_i32 s0, s33, 16                                   // 00000000BE5C: 81009021
	s_delay_alu instid0(SALU_CYCLE_1) | instskip(SKIP_1) | instid1(VALU_DEP_2)// 00000000BE60: BF870129
	v_dual_add_nc_u32 v14, 2, v0 :: v_dual_mov_b32 v4, s0      // 00000000BE64: CF408082 00000000 0400000E
	s_add_co_i32 s0, s33, 20                                   // 00000000BE70: 81009421
	v_dual_lshlrev_b32 v5, 20, v1 :: v_dual_add_nc_u32 v1, 1, v0// 00000000BE74: CF450094 00010081 01000005
	v_add_nc_u32_e32 v15, 3, v0                                // 00000000BE80: 4A1E0083
	s_delay_alu instid0(VALU_DEP_2) | instskip(SKIP_2) | instid1(VALU_DEP_1)// 00000000BE84: BF8700B2
	v_add_nc_u64_e32 v[2:3], src_flat_scratch_base_lo, v[4:5]  // 00000000BE88: 500408E6
	v_mov_b32_e32 v4, s0                                       // 00000000BE8C: 7E080200
	s_add_co_i32 s0, s33, 24                                   // 00000000BE90: 81009821
	v_add_nc_u64_e32 v[6:7], src_flat_scratch_base_lo, v[4:5]  // 00000000BE94: 500C08E6
	v_mov_b32_e32 v4, s0                                       // 00000000BE98: 7E080200
	s_add_co_i32 s0, s33, 28                                   // 00000000BE9C: 81009C21
	flat_store_b32 v[2:3], v0 scope:SCOPE_SYS                  // 00000000BEA0: EC06807C 000C0000 00000002
	s_wait_storecnt 0x0                                        // 00000000BEAC: BFC10000
	flat_store_b32 v[6:7], v1 scope:SCOPE_SYS                  // 00000000BEB0: EC06807C 008C0000 00000006
	s_wait_storecnt 0x0                                        // 00000000BEBC: BFC10000
	v_add_nc_u64_e32 v[8:9], src_flat_scratch_base_lo, v[4:5]  // 00000000BEC0: 501008E6
	v_mov_b32_e32 v4, s0                                       // 00000000BEC4: 7E080200
	s_add_co_i32 s0, s33, 32                                   // 00000000BEC8: 8100A021
	s_wait_xcnt 0x0                                            // 00000000BECC: BFC50000
	v_add_nc_u32_e32 v1, 4, v0                                 // 00000000BED0: 4A020084
	s_delay_alu instid0(VALU_DEP_2)                            // 00000000BED4: BF870002
	v_add_nc_u64_e32 v[42:43], src_flat_scratch_base_lo, v[4:5]// 00000000BED8: 505408E6
	v_mov_b32_e32 v4, s0                                       // 00000000BEDC: 7E080200
	s_add_co_i32 s0, s33, 36                                   // 00000000BEE0: 8100A421
	flat_store_b32 v[8:9], v14 scope:SCOPE_SYS                 // 00000000BEE4: EC06807C 070C0000 00000008
	s_wait_storecnt 0x0                                        // 00000000BEF0: BFC10000
	flat_store_b32 v[42:43], v15 scope:SCOPE_SYS               // 00000000BEF4: EC06807C 078C0000 0000002A
	s_wait_storecnt 0x0                                        // 00000000BF00: BFC10000
	v_add_nc_u64_e32 v[10:11], src_flat_scratch_base_lo, v[4:5]// 00000000BF04: 501408E6
	s_wait_xcnt 0x1                                            // 00000000BF08: BFC50001
	v_dual_mov_b32 v4, s0 :: v_dual_add_nc_u32 v8, 5, v0       // 00000000BF0C: CF210000 00000085 08000004
	s_add_co_i32 s0, s33, 40                                   // 00000000BF18: 8100A821
	v_dual_add_nc_u32 v9, 6, v0 :: v_dual_add_nc_u32 v14, 7, v0// 00000000BF1C: CF410086 00000087 0E000009
	s_delay_alu instid0(VALU_DEP_2) | instskip(SKIP_2) | instid1(VALU_DEP_1)// 00000000BF28: BF8700B2
	v_add_nc_u64_e32 v[12:13], src_flat_scratch_base_lo, v[4:5]// 00000000BF2C: 501808E6
	v_mov_b32_e32 v4, s0                                       // 00000000BF30: 7E080200
	s_add_co_i32 s0, s33, 44                                   // 00000000BF34: 8100AC21
	v_add_nc_u64_e32 v[6:7], src_flat_scratch_base_lo, v[4:5]  // 00000000BF38: 500C08E6
	v_mov_b32_e32 v4, s0                                       // 00000000BF3C: 7E080200
	s_mov_b32 s0, exec_lo                                      // 00000000BF40: BE80007E
	s_delay_alu instid0(VALU_DEP_1)                            // 00000000BF44: BF870001
	v_add_nc_u64_e32 v[4:5], src_flat_scratch_base_lo, v[4:5]  // 00000000BF48: 500808E6
	flat_store_b32 v[10:11], v1 scope:SCOPE_SYS                // 00000000BF4C: EC06807C 008C0000 0000000A
	s_wait_storecnt 0x0                                        // 00000000BF58: BFC10000
	flat_store_b32 v[12:13], v8 scope:SCOPE_SYS                // 00000000BF5C: EC06807C 040C0000 0000000C
	s_wait_storecnt 0x0                                        // 00000000BF68: BFC10000
	flat_store_b32 v[6:7], v9 scope:SCOPE_SYS                  // 00000000BF6C: EC06807C 048C0000 00000006
	s_wait_storecnt 0x0                                        // 00000000BF78: BFC10000
	flat_store_b32 v[4:5], v14 scope:SCOPE_SYS                 // 00000000BF7C: EC06807C 070C0000 00000004
	s_wait_storecnt 0x0                                        // 00000000BF88: BFC10000
	s_wait_xcnt 0x0                                            // 00000000BF8C: BFC50000
	v_cmpx_lt_u32_e32 1, v0                                    // 00000000BF90: 7D920081
	s_xor_b32 s34, exec_lo, s0                                 // 00000000BF94: 8D22007E
	s_cbranch_execz 24                                         // 00000000BF98: BFA50018 <_Z3fibj+0x238>
	v_dual_add_nc_u32 v1, -1, v0 :: v_dual_mov_b32 v41, v0     // 00000000BF9C: CF4080C1 00000100 29000001
	s_get_pc_i64 s[36:37]                                      // 00000000BFA8: BEA44700
	s_add_nc_u64 s[36:37], s[36:37], lit64(0xfffffffffffffe18) // 00000000BFAC: A9A4FE24 FFFFFE18 FFFFFFFF
	s_delay_alu instid0(VALU_DEP_1) | instskip(SKIP_1) | instid1(VALU_DEP_1)// 00000000BFB8: BF8700A1
	v_mov_b32_e32 v0, v1                                       // 00000000BFBC: 7E000301
	s_swap_pc_i64 s[30:31], s[36:37]                           // 00000000BFC0: BE9E4924
	v_dual_mov_b32 v40, v0 :: v_dual_add_nc_u32 v0, -2, v41    // 00000000BFC4: CF210100 000000C2 00002928
	s_swap_pc_i64 s[30:31], s[36:37]                           // 00000000BFD0: BE9E4924
	flat_load_b32 v1, v[42:43] scope:SCOPE_SYS                 // 00000000BFD4: EC05007C 000C0001 0000002A
	s_wait_loadcnt 0x0                                         // 00000000BFE0: BFC00000
	v_sub_nc_u32_e32 v2, v40, v41                              // 00000000BFE4: 4C045328
	s_delay_alu instid0(VALU_DEP_1) | instskip(SKIP_1) | instid1(VALU_DEP_1)// 00000000BFE8: BF8700A1
	v_add_nc_u32_e32 v0, v2, v0                                // 00000000BFEC: 4A000102
	s_wait_dscnt 0x0                                           // 00000000BFF0: BFC60000
	v_add3_u32 v1, v0, v1, -3                                  // 00000000BFF4: D6550001 030E0300
	s_wait_xcnt 0x0                                            // 00000000BFFC: BFC50000
	s_and_not1_saveexec_b32 s0, s34                            // 00000000C000: BE803022
	s_cbranch_execz 4                                          // 00000000C004: BFA50004 <_Z3fibj+0x254>
	flat_load_b32 v1, v[2:3] scope:SCOPE_SYS                   // 00000000C008: EC05007C 000C0001 00000002
	s_wait_loadcnt 0x0                                         // 00000000C014: BFC00000
	s_wait_xcnt 0x0                                            // 00000000C018: BFC50000
	s_or_b32 exec_lo, exec_lo, s0                              // 00000000C01C: 8C7E007E
	s_clause 0x3                                               // 00000000C020: BF850003
	scratch_load_b32 v43, off, s33                             // 00000000C024: ED050021 0000002B 00000000
	scratch_load_b32 v42, off, s33 offset:4                    // 00000000C030: ED050021 0000002A 00000400
	scratch_load_b32 v41, off, s33 offset:8                    // 00000000C03C: ED050021 00000029 00000800
	scratch_load_b32 v40, off, s33 offset:12                   // 00000000C048: ED050021 00000028 00000C00
	v_readlane_b32 s30, v44, 3                                 // 00000000C054: D760001E 0001072C
	s_wait_dscnt 0x0                                           // 00000000C05C: BFC60000
	v_mov_b32_e32 v0, v1                                       // 00000000C060: 7E000301
	v_readlane_b32 s31, v44, 4                                 // 00000000C064: D760001F 0001092C
	v_readlane_b32 s37, v44, 2                                 // 00000000C06C: D7600025 0001052C
	v_readlane_b32 s36, v44, 1                                 // 00000000C074: D7600024 0001032C
	v_readlane_b32 s34, v44, 0                                 // 00000000C07C: D7600022 0001012C
	s_mov_b32 s32, s33                                         // 00000000C084: BEA00021
	v_readlane_b32 s0, v44, 5                                  // 00000000C088: D7600000 00010B2C
	s_wait_xcnt 0x0                                            // 00000000C090: BFC50000
	s_or_saveexec_b32 s1, -1                                   // 00000000C094: BE8122C1
	scratch_load_b32 v44, off, s33 offset:48                   // 00000000C098: ED050021 0000002C 00003000
	s_wait_xcnt 0x0                                            // 00000000C0A4: BFC50000
	s_mov_b32 exec_lo, s1                                      // 00000000C0A8: BEFE0001
	s_mov_b32 s33, s0                                          // 00000000C0AC: BEA10000
	s_wait_loadcnt 0x0                                         // 00000000C0B0: BFC00000
	s_set_pc_i64 s[30:31]                                      // 00000000C0B4: BE80481E
	s_nop 0                                                    // 00000000C0B8: BF800000
	s_nop 0                                                    // 00000000C0BC: BF800000
	s_nop 0                                                    // 00000000C0C0: BF800000
	s_nop 0                                                    // 00000000C0C4: BF800000
	s_nop 0                                                    // 00000000C0C8: BF800000
	s_nop 0                                                    // 00000000C0CC: BF800000
	s_nop 0                                                    // 00000000C0D0: BF800000
	s_nop 0                                                    // 00000000C0D4: BF800000
	s_nop 0                                                    // 00000000C0D8: BF800000
	s_nop 0                                                    // 00000000C0DC: BF800000
	s_nop 0                                                    // 00000000C0E0: BF800000
	s_nop 0                                                    // 00000000C0E4: BF800000
	s_nop 0                                                    // 00000000C0E8: BF800000
	s_nop 0                                                    // 00000000C0EC: BF800000
	s_nop 0                                                    // 00000000C0F0: BF800000
	s_nop 0                                                    // 00000000C0F4: BF800000
	s_nop 0                                                    // 00000000C0F8: BF800000
	s_nop 0                                                    // 00000000C0FC: BF800000

000000000000c100 <recursion>:
	s_clause 0x1                                               // 00000000C100: BF850001
	s_load_b32 s2, s[0:1], 0x2c                                // 00000000C104: F4000080 F800002C
	s_load_b128 s[48:51], s[0:1], 0x0                          // 00000000C10C: F4004C00 F8000000
	s_wait_xcnt 0x0                                            // 00000000C114: BFC50000
	s_bfe_u32 s0, ttmp6, 0x4000c                               // 00000000C118: 9300FF72 0004000C
	s_and_b32 s1, ttmp6, 15                                    // 00000000C120: 8B018F72
	s_add_co_i32 s0, s0, 1                                     // 00000000C124: 81008100
	s_getreg_b32 s3, hwreg(HW_REG_IB_STS2, 6, 4)               // 00000000C128: B883199C
	s_mul_i32 s0, ttmp9, s0                                    // 00000000C12C: 96000075
	s_mov_b32 s32, 0                                           // 00000000C130: BEA00080
	s_add_co_i32 s1, s1, s0                                    // 00000000C134: 81010001
	s_wait_kmcnt 0x0                                           // 00000000C138: BFC70000
	s_and_b32 s2, s2, 0xffff                                   // 00000000C13C: 8B02FF02 0000FFFF
	s_cmp_eq_u32 s3, 0                                         // 00000000C144: BF068003
	s_cselect_b32 s0, ttmp9, s1                                // 00000000C148: 98000175
	s_delay_alu instid0(SALU_CYCLE_1)                          // 00000000C14C: BF870009
	v_mad_u32 v40, s0, s2, v0                                  // 00000000C150: D6350028 04000400
	s_get_pc_i64 s[0:1]                                        // 00000000C158: BE804700
	s_add_nc_u64 s[0:1], s[0:1], lit64(0xfffffffffffffc68)     // 00000000C15C: A980FE00 FFFFFC68 FFFFFFFF
	global_load_b32 v0, v40, s[50:51] scale_offset             // 00000000C168: EE050032 00010000 00000028
	s_wait_loadcnt 0x0                                         // 00000000C174: BFC00000
	v_and_b32_e32 v0, 15, v0                                   // 00000000C178: 3600008F
	s_swap_pc_i64 s[30:31], s[0:1]                             // 00000000C17C: BE9E4900
	global_store_b32 v40, v0, s[48:49] scale_offset            // 00000000C180: EE068030 00010000 00000028
	s_endpgm                                                   // 00000000C18C: BFB00000
	s_nop 0                                                    // 00000000C190: BF800000
	s_nop 0                                                    // 00000000C194: BF800000
	s_nop 0                                                    // 00000000C198: BF800000
	s_nop 0                                                    // 00000000C19C: BF800000
	s_nop 0                                                    // 00000000C1A0: BF800000
	s_nop 0                                                    // 00000000C1A4: BF800000
	s_nop 0                                                    // 00000000C1A8: BF800000
	s_nop 0                                                    // 00000000C1AC: BF800000
	s_nop 0                                                    // 00000000C1B0: BF800000
	s_nop 0                                                    // 00000000C1B4: BF800000
	s_nop 0                                                    // 00000000C1B8: BF800000
	s_nop 0                                                    // 00000000C1BC: BF800000
	s_nop 0                                                    // 00000000C1C0: BF800000
	s_nop 0                                                    // 00000000C1C4: BF800000
	s_nop 0                                                    // 00000000C1C8: BF800000
	s_nop 0                                                    // 00000000C1CC: BF800000
	s_nop 0                                                    // 00000000C1D0: BF800000
	s_nop 0                                                    // 00000000C1D4: BF800000
	s_nop 0                                                    // 00000000C1D8: BF800000
	s_nop 0                                                    // 00000000C1DC: BF800000
	s_nop 0                                                    // 00000000C1E0: BF800000
	s_nop 0                                                    // 00000000C1E4: BF800000
	s_nop 0                                                    // 00000000C1E8: BF800000
	s_nop 0                                                    // 00000000C1EC: BF800000
	s_nop 0                                                    // 00000000C1F0: BF800000
	s_nop 0                                                    // 00000000C1F4: BF800000
	s_nop 0                                                    // 00000000C1F8: BF800000
	s_nop 0                                                    // 00000000C1FC: BF800000

000000000000c200 <variable_array>:
	s_load_b32 s2, s[0:1], 0x2c                                // 00000000C200: F4000080 F800002C
	s_bfe_u32 s3, ttmp6, 0x4000c                               // 00000000C208: 9303FF72 0004000C
	s_load_b128 s[4:7], s[0:1], 0x0                            // 00000000C210: F4004100 F8000000
	s_add_co_i32 s3, s3, 1                                     // 00000000C218: 81038103
	s_and_b32 s8, ttmp6, 15                                    // 00000000C21C: 8B088F72
	s_mul_i32 s3, ttmp9, s3                                    // 00000000C220: 96030375
	s_getreg_b32 s9, hwreg(HW_REG_IB_STS2, 6, 4)               // 00000000C224: B889199C
	s_add_co_i32 s8, s8, s3                                    // 00000000C228: 81080308
	s_mov_b32 s33, 0                                           // 00000000C22C: BEA10080
	s_mov_b32 s32, 16                                          // 00000000C230: BEA00090
	v_mov_b32_e32 v4, 0                                        // 00000000C234: 7E080280
	s_wait_kmcnt 0x0                                           // 00000000C238: BFC70000
	s_and_b32 s2, s2, 0xffff                                   // 00000000C23C: 8B02FF02 0000FFFF
	s_cmp_eq_u32 s9, 0                                         // 00000000C244: BF068009
	s_cselect_b32 s3, ttmp9, s8                                // 00000000C248: 98030875
	s_delay_alu instid0(SALU_CYCLE_1)                          // 00000000C24C: BF870009
	v_mad_u32 v0, s3, s2, v0                                   // 00000000C250: D6350000 04000403
	s_load_b64 s[2:3], s[0:1], 0x10                            // 00000000C258: F4002080 F8000010
	global_load_b32 v6, v0, s[6:7] scale_offset                // 00000000C260: EE050006 00010006 00000000
	v_ashrrev_i32_e32 v1, 31, v0                               // 00000000C26C: 3402009F
	s_wait_xcnt 0x0                                            // 00000000C270: BFC50000
	s_mov_b32 s7, 0                                            // 00000000C274: BE870080
	s_mov_b32 s6, exec_lo                                      // 00000000C278: BE86007E
	s_wait_loadcnt 0x0                                         // 00000000C27C: BFC00000
	v_cmpx_ne_u32_e32 0, v6                                    // 00000000C280: 7D9A0C80
	s_cbranch_execz 110                                        // 00000000C284: BFA5006E <variable_array+0x240>
	s_load_b32 s8, s[0:1], 0x18                                // 00000000C288: F4000200 F8000018
	v_lshl_add_u32 v2, v6, 2, 15                               // 00000000C290: D6460002 023D0506
	s_wait_xcnt 0x0                                            // 00000000C298: BFC50000
	s_mov_b32 s1, exec_lo                                      // 00000000C29C: BE81007E
	s_mov_b32 s0, 0                                            // 00000000C2A0: BE800080
	s_delay_alu instid0(VALU_DEP_1)                            // 00000000C2A4: BF870001
	v_and_b32_e32 v2, -16, v2                                  // 00000000C2A8: 360404D0
	s_ctz_i32_b32 s9, s1                                       // 00000000C2AC: BE890801
	s_delay_alu instid0(VALU_DEP_1) | instid1(SALU_CYCLE_1)    // 00000000C2B0: BF870481
	v_readlane_b32 s10, v2, s9                                 // 00000000C2B4: D760000A 00001302
	s_bitset0_b32 s1, s9                                       // 00000000C2BC: BE811009
	s_max_u32 s0, s0, s10                                      // 00000000C2C0: 8A800A00
	s_cmp_lg_u32 s1, 0                                         // 00000000C2C4: BF078001
	s_cbranch_scc1 65528                                       // 00000000C2C8: BFA2FFF8 <variable_array+0xac>
	s_wait_kmcnt 0x0                                           // 00000000C2CC: BFC70000
	s_cvt_f32_u32 s1, s8                                       // 00000000C2D0: BE816508
	v_dual_mov_b32 v7, s32 :: v_dual_mov_b32 v5, 0             // 00000000C2D4: CF208020 00000080 05000007
	s_sub_co_i32 s10, 0, s8                                    // 00000000C2E0: 818A0880
	s_delay_alu instid0(SALU_CYCLE_1) | instskip(SKIP_1) | instid1(VALU_DEP_1)// 00000000C2E4: BF8700A9
	v_rcp_iflag_f32_e32 v2, s1                                 // 00000000C2E8: 7E045601
	s_mov_b32 s1, 0                                            // 00000000C2EC: BE810080
	v_lshl_add_u32 v8, s0, 5, v7                               // 00000000C2F0: D6460008 041D0A00
	s_delay_alu instid0(VALU_DEP_1) | instskip(NEXT) | instid1(TRANS32_DEP_1)// 00000000C2F8: BF870291
	v_readfirstlane_b32 s32, v8                                // 00000000C2FC: 7E400508
	v_readfirstlane_b32 s9, v2                                 // 00000000C300: 7E120502
	v_mbcnt_lo_u32_b32 v2, -1, 0                               // 00000000C304: D71F0002 000100C1
	v_mov_b32_e32 v4, v0                                       // 00000000C30C: 7E080300
	s_mul_f32 s9, s9, 0x4f7ffffe                               // 00000000C310: A209FF09 4F7FFFFE
	s_delay_alu instid0(VALU_DEP_2) | instskip(NEXT) | instid1(SALU_CYCLE_2)// 00000000C318: BF870512
	v_dual_mov_b32 v2, v7 :: v_dual_lshlrev_b32 v3, 20, v2     // 00000000C31C: CA220107 02020494
	s_cvt_u32_f32 s9, s9                                       // 00000000C324: BE896709
	s_delay_alu instid0(SALU_CYCLE_3) | instskip(NEXT) | instid1(SALU_CYCLE_1)// 00000000C328: BF87049B
	s_mul_i32 s10, s10, s9                                     // 00000000C32C: 960A090A
	s_mul_hi_u32 s0, s9, s10                                   // 00000000C330: 96800A09
	s_delay_alu instid0(SALU_CYCLE_1)                          // 00000000C334: BF870009
	s_add_co_i32 s0, s9, s0                                    // 00000000C338: 81000009
	s_mov_b32 s9, 0                                            // 00000000C33C: BE890080
	v_mul_u64_e32 v[8:9], s[0:1], v[4:5]                       // 00000000C340: 54100800
	v_add_nc_u32_e32 v4, 1, v4                                 // 00000000C344: 4A080881
	s_delay_alu instid0(VALU_DEP_2) | instskip(SKIP_1) | instid1(VALU_DEP_1)// 00000000C348: BF8700A2
	v_mul_lo_u32 v8, s8, v9                                    // 00000000C34C: D72C0008 00021208
	v_not_b32_e32 v9, v9                                       // 00000000C354: 7E126F09
	v_mul_lo_u32 v9, s8, v9                                    // 00000000C358: D72C0009 00021208
	s_delay_alu instid0(VALU_DEP_3) | instskip(NEXT) | instid1(VALU_DEP_1)// 00000000C360: BF870093
	v_sub_nc_u32_e32 v8, v0, v8                                // 00000000C364: 4C101100
	v_add_nc_u32_e32 v8, s9, v8                                // 00000000C368: 4A101009
	s_delay_alu instid0(VALU_DEP_3) | instskip(NEXT) | instid1(VALU_DEP_2)// 00000000C36C: BF870113
	v_add3_u32 v9, v0, v9, s9                                  // 00000000C370: D6550009 00261300
	v_cmp_le_u32_e32 vcc_lo, s8, v8                            // 00000000C378: 7C961008
	s_delay_alu instid0(VALU_DEP_2) | instskip(NEXT) | instid1(VALU_DEP_1)// 00000000C37C: BF870092
	v_cndmask_b32_e32 v8, v8, v9, vcc_lo                       // 00000000C380: 02101308
	v_subrev_nc_u32_e32 v9, s8, v8                             // 00000000C384: 4E121008
	v_cmp_le_u32_e32 vcc_lo, s8, v8                            // 00000000C388: 7C961008
	s_delay_alu instid0(VALU_DEP_2)                            // 00000000C38C: BF870002
	v_cndmask_b32_e32 v8, v8, v9, vcc_lo                       // 00000000C390: 02101308
	global_load_b32 v8, v8, s[2:3] scale_offset                // 00000000C394: EE050002 00010008 00000008
	s_wait_loadcnt 0x0                                         // 00000000C3A0: BFC00000
	v_xor_b32_e32 v10, s9, v8                                  // 00000000C3A4: 3A141009
	s_add_co_i32 s9, s9, 1                                     // 00000000C3A8: 81098109
	s_wait_xcnt 0x0                                            // 00000000C3AC: BFC50000
	v_add_nc_u64_e32 v[8:9], src_flat_scratch_base_lo, v[2:3]  // 00000000C3B0: 501004E6
	v_cmp_eq_u32_e32 vcc_lo, s9, v6                            // 00000000C3B4: 7C940C09
	v_add_nc_u32_e32 v2, 4, v2                                 // 00000000C3B8: 4A040484
	s_or_b32 s7, vcc_lo, s7                                    // 00000000C3BC: 8C07076A
	flat_store_b32 v[8:9], v10 scope:SCOPE_SYS                 // 00000000C3C0: EC06807C 050C0000 00000008
	s_wait_storecnt 0x0                                        // 00000000C3CC: BFC10000
	s_wait_xcnt 0x0                                            // 00000000C3D0: BFC50000
	s_and_not1_b32 exec_lo, exec_lo, s7                        // 00000000C3D4: 917E077E
	s_cbranch_execnz 65497                                     // 00000000C3D8: BFA6FFD9 <variable_array+0x140>
	s_or_b32 exec_lo, exec_lo, s7                              // 00000000C3DC: 8C7E077E
	v_dual_lshlrev_b32 v2, 2, v6 :: v_dual_mov_b32 v4, 0       // 00000000C3E0: CF448082 00060080 04000002
	s_mov_b32 s0, 0                                            // 00000000C3EC: BE800080
	s_delay_alu instid0(VALU_DEP_1)                            // 00000000C3F0: BF870001
	v_add3_u32 v2, v2, v7, -4                                  // 00000000C3F4: D6550002 03120F02
	s_delay_alu instid0(VALU_DEP_1) | instskip(SKIP_2) | instid1(VALU_DEP_2)// 00000000C3FC: BF870131
	v_add_nc_u64_e32 v[8:9], src_flat_scratch_base_lo, v[2:3]  // 00000000C400: 501004E6
	v_add_nc_u32_e32 v6, -1, v6                                // 00000000C404: 4A0C0CC1
	v_add_nc_u32_e32 v2, -4, v2                                // 00000000C408: 4A0404C4
	v_cmp_eq_u32_e32 vcc_lo, 0, v6                             // 00000000C40C: 7C940C80
	flat_load_b32 v5, v[8:9] scope:SCOPE_SYS                   // 00000000C410: EC05007C 000C0005 00000008
	s_wait_loadcnt 0x0                                         // 00000000C41C: BFC00000
	s_or_b32 s0, vcc_lo, s0                                    // 00000000C420: 8C00006A
	s_wait_dscnt 0x0                                           // 00000000C424: BFC60000
	v_mad_u32 v4, v4, 31, v5                                   // 00000000C428: D6350004 04153F04
	s_wait_xcnt 0x0                                            // 00000000C430: BFC50000
	s_and_not1_b32 exec_lo, exec_lo, s0                        // 00000000C434: 917E007E
	s_cbranch_execnz 65520                                     // 00000000C438: BFA6FFF0 <variable_array+0x1fc>
	s_or_b32 exec_lo, exec_lo, s0                              // 00000000C43C: 8C7E007E
	s_delay_alu instid0(SALU_CYCLE_1)                          // 00000000C440: BF870009
	s_or_b32 exec_lo, exec_lo, s6                              // 00000000C444: 8C7E067E
	v_lshl_add_u64 v[0:1], v[0:1], 2, s[4:5]                   // 00000000C448: D6520000 00110500
	global_store_b32 v[0:1], v4, off                           // 00000000C450: EE06807C 02000000 00000000
	s_endpgm                                                   // 00000000C45C: BFB00000
	s_code_end                                                 // 00000000C460: BF9F0000
	s_code_end                                                 // 00000000C464: BF9F0000
	s_code_end                                                 // 00000000C468: BF9F0000
	s_code_end                                                 // 00000000C46C: BF9F0000
	s_code_end                                                 // 00000000C470: BF9F0000
	s_code_end                                                 // 00000000C474: BF9F0000
	s_code_end                                                 // 00000000C478: BF9F0000
	s_code_end                                                 // 00000000C47C: BF9F0000
	s_code_end                                                 // 00000000C480: BF9F0000
	s_code_end                                                 // 00000000C484: BF9F0000
	s_code_end                                                 // 00000000C488: BF9F0000
	s_code_end                                                 // 00000000C48C: BF9F0000
	s_code_end                                                 // 00000000C490: BF9F0000
	s_code_end                                                 // 00000000C494: BF9F0000
	s_code_end                                                 // 00000000C498: BF9F0000
	s_code_end                                                 // 00000000C49C: BF9F0000
	s_code_end                                                 // 00000000C4A0: BF9F0000
	s_code_end                                                 // 00000000C4A4: BF9F0000
	s_code_end                                                 // 00000000C4A8: BF9F0000
	s_code_end                                                 // 00000000C4AC: BF9F0000
	s_code_end                                                 // 00000000C4B0: BF9F0000
	s_code_end                                                 // 00000000C4B4: BF9F0000
	s_code_end                                                 // 00000000C4B8: BF9F0000
	s_code_end                                                 // 00000000C4BC: BF9F0000
	s_code_end                                                 // 00000000C4C0: BF9F0000
	s_code_end                                                 // 00000000C4C4: BF9F0000
	s_code_end                                                 // 00000000C4C8: BF9F0000
	s_code_end                                                 // 00000000C4CC: BF9F0000
	s_code_end                                                 // 00000000C4D0: BF9F0000
	s_code_end                                                 // 00000000C4D4: BF9F0000
	s_code_end                                                 // 00000000C4D8: BF9F0000
	s_code_end                                                 // 00000000C4DC: BF9F0000
	s_code_end                                                 // 00000000C4E0: BF9F0000
	s_code_end                                                 // 00000000C4E4: BF9F0000
	s_code_end                                                 // 00000000C4E8: BF9F0000
	s_code_end                                                 // 00000000C4EC: BF9F0000
	s_code_end                                                 // 00000000C4F0: BF9F0000
	s_code_end                                                 // 00000000C4F4: BF9F0000
	s_code_end                                                 // 00000000C4F8: BF9F0000
	s_code_end                                                 // 00000000C4FC: BF9F0000
	s_code_end                                                 // 00000000C500: BF9F0000
	s_code_end                                                 // 00000000C504: BF9F0000
	s_code_end                                                 // 00000000C508: BF9F0000
	s_code_end                                                 // 00000000C50C: BF9F0000
	s_code_end                                                 // 00000000C510: BF9F0000
	s_code_end                                                 // 00000000C514: BF9F0000
	s_code_end                                                 // 00000000C518: BF9F0000
	s_code_end                                                 // 00000000C51C: BF9F0000
	s_code_end                                                 // 00000000C520: BF9F0000
	s_code_end                                                 // 00000000C524: BF9F0000
	s_code_end                                                 // 00000000C528: BF9F0000
	s_code_end                                                 // 00000000C52C: BF9F0000
	s_code_end                                                 // 00000000C530: BF9F0000
	s_code_end                                                 // 00000000C534: BF9F0000
	s_code_end                                                 // 00000000C538: BF9F0000
	s_code_end                                                 // 00000000C53C: BF9F0000
	s_code_end                                                 // 00000000C540: BF9F0000
	s_code_end                                                 // 00000000C544: BF9F0000
	s_code_end                                                 // 00000000C548: BF9F0000
	s_code_end                                                 // 00000000C54C: BF9F0000
	s_code_end                                                 // 00000000C550: BF9F0000
	s_code_end                                                 // 00000000C554: BF9F0000
	s_code_end                                                 // 00000000C558: BF9F0000
	s_code_end                                                 // 00000000C55C: BF9F0000
	s_code_end                                                 // 00000000C560: BF9F0000
	s_code_end                                                 // 00000000C564: BF9F0000
	s_code_end                                                 // 00000000C568: BF9F0000
	s_code_end                                                 // 00000000C56C: BF9F0000
	s_code_end                                                 // 00000000C570: BF9F0000
	s_code_end                                                 // 00000000C574: BF9F0000
	s_code_end                                                 // 00000000C578: BF9F0000
	s_code_end                                                 // 00000000C57C: BF9F0000
	s_code_end                                                 // 00000000C580: BF9F0000
	s_code_end                                                 // 00000000C584: BF9F0000
	s_code_end                                                 // 00000000C588: BF9F0000
	s_code_end                                                 // 00000000C58C: BF9F0000
	s_code_end                                                 // 00000000C590: BF9F0000
	s_code_end                                                 // 00000000C594: BF9F0000
	s_code_end                                                 // 00000000C598: BF9F0000
	s_code_end                                                 // 00000000C59C: BF9F0000
	s_code_end                                                 // 00000000C5A0: BF9F0000
	s_code_end                                                 // 00000000C5A4: BF9F0000
	s_code_end                                                 // 00000000C5A8: BF9F0000
	s_code_end                                                 // 00000000C5AC: BF9F0000
	s_code_end                                                 // 00000000C5B0: BF9F0000
	s_code_end                                                 // 00000000C5B4: BF9F0000
	s_code_end                                                 // 00000000C5B8: BF9F0000
	s_code_end                                                 // 00000000C5BC: BF9F0000
	s_code_end                                                 // 00000000C5C0: BF9F0000
	s_code_end                                                 // 00000000C5C4: BF9F0000
	s_code_end                                                 // 00000000C5C8: BF9F0000
	s_code_end                                                 // 00000000C5CC: BF9F0000
	s_code_end                                                 // 00000000C5D0: BF9F0000
	s_code_end                                                 // 00000000C5D4: BF9F0000
	s_code_end                                                 // 00000000C5D8: BF9F0000
	s_code_end                                                 // 00000000C5DC: BF9F0000
	s_code_end                                                 // 00000000C5E0: BF9F0000
	s_code_end                                                 // 00000000C5E4: BF9F0000
	s_code_end                                                 // 00000000C5E8: BF9F0000
	s_code_end                                                 // 00000000C5EC: BF9F0000
	s_code_end                                                 // 00000000C5F0: BF9F0000
	s_code_end                                                 // 00000000C5F4: BF9F0000
	s_code_end                                                 // 00000000C5F8: BF9F0000
	s_code_end                                                 // 00000000C5FC: BF9F0000
