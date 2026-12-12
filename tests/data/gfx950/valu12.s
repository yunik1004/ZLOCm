
/data/gfx950/valu12.co:	file format elf64-amdgpu

Disassembly of section .text:

0000000000004500 <dpp_shr>:
	s_load_dword s3, s[0:1], 0x2c                              // 000000004500: C00200C0 0000002C
	s_load_dword s4, s[0:1], 0x18                              // 000000004508: C0020100 00000018
	s_waitcnt lgkmcnt(0)                                       // 000000004510: BF8CC07F
	s_and_b32 s3, s3, 0xffff                                   // 000000004514: 8603FF03 0000FFFF
	s_mul_i32 s2, s2, s3                                       // 00000000451C: 92020302
	v_add_lshl_u32 v0, s2, v0, 3                               // 000000004520: D1FE0000 020E0002
	v_or_b32_e32 v1, 7, v0                                     // 000000004528: 28020087
	v_cmp_gt_i32_e32 vcc, s4, v1                               // 00000000452C: 7D880204
	s_and_saveexec_b64 s[2:3], vcc                             // 000000004530: BE82206A
	s_cbranch_execz 24                                         // 000000004534: BF880018 <dpp_shr+0x98>
	s_load_dwordx4 s[0:3], s[0:1], 0x0                         // 000000004538: C00A0000 00000000
	v_ashrrev_i32_e32 v1, 31, v0                               // 000000004540: 2202009F
	v_lshlrev_b64 v[4:5], 2, v[0:1]                            // 000000004544: D28F0004 00020082
	s_waitcnt lgkmcnt(0)                                       // 00000000454C: BF8CC07F
	v_lshl_add_u64 v[6:7], s[2:3], 0, v[4:5]                   // 000000004550: D2080006 04110002
	global_load_dword v8, v[6:7], off offset:16                // 000000004558: DC508010 087F0006
	global_load_dwordx4 v[0:3], v[6:7], off                    // 000000004560: DC5C8000 007F0006
	v_lshl_add_u64 v[4:5], s[0:1], 0, v[4:5]                   // 000000004568: D2080004 04110000
	s_waitcnt vmcnt(1)                                         // 000000004570: BF8C0F71
	v_and_b32_e32 v6, 1, v8                                    // 000000004574: 260C1081
	s_waitcnt vmcnt(0)                                         // 000000004578: BF8C0F70
	v_cmp_ne_u32_e32 vcc, 0, v6                                // 00000000457C: 7D9A0C80
	s_and_saveexec_b64 s[20:21], vcc                           // 000000004580: BE94206A
	v_mov_b32_dpp v3, v0 row_shr:1 row_mask:0xf bank_mask:0xf  // 000000004584: 7E0602FA FF011100
	s_mov_b64 exec, s[20:21]                                   // 00000000458C: BEFE0114
	global_store_dword v[4:5], v3, off                         // 000000004590: DC708000 007F0304
	s_endpgm                                                   // 000000004598: BF810000
	s_nop 0                                                    // 00000000459C: BF800000
	s_nop 0                                                    // 0000000045A0: BF800000
	s_nop 0                                                    // 0000000045A4: BF800000
	s_nop 0                                                    // 0000000045A8: BF800000
	s_nop 0                                                    // 0000000045AC: BF800000
	s_nop 0                                                    // 0000000045B0: BF800000
	s_nop 0                                                    // 0000000045B4: BF800000
	s_nop 0                                                    // 0000000045B8: BF800000
	s_nop 0                                                    // 0000000045BC: BF800000
	s_nop 0                                                    // 0000000045C0: BF800000
	s_nop 0                                                    // 0000000045C4: BF800000
	s_nop 0                                                    // 0000000045C8: BF800000
	s_nop 0                                                    // 0000000045CC: BF800000
	s_nop 0                                                    // 0000000045D0: BF800000
	s_nop 0                                                    // 0000000045D4: BF800000
	s_nop 0                                                    // 0000000045D8: BF800000
	s_nop 0                                                    // 0000000045DC: BF800000
	s_nop 0                                                    // 0000000045E0: BF800000
	s_nop 0                                                    // 0000000045E4: BF800000
	s_nop 0                                                    // 0000000045E8: BF800000
	s_nop 0                                                    // 0000000045EC: BF800000
	s_nop 0                                                    // 0000000045F0: BF800000
	s_nop 0                                                    // 0000000045F4: BF800000
	s_nop 0                                                    // 0000000045F8: BF800000
	s_nop 0                                                    // 0000000045FC: BF800000

0000000000004600 <dpp_shr_bc>:
	s_load_dword s3, s[0:1], 0x2c                              // 000000004600: C00200C0 0000002C
	s_load_dword s4, s[0:1], 0x18                              // 000000004608: C0020100 00000018
	s_waitcnt lgkmcnt(0)                                       // 000000004610: BF8CC07F
	s_and_b32 s3, s3, 0xffff                                   // 000000004614: 8603FF03 0000FFFF
	s_mul_i32 s2, s2, s3                                       // 00000000461C: 92020302
	v_add_lshl_u32 v0, s2, v0, 3                               // 000000004620: D1FE0000 020E0002
	v_or_b32_e32 v1, 7, v0                                     // 000000004628: 28020087
	v_cmp_gt_i32_e32 vcc, s4, v1                               // 00000000462C: 7D880204
	s_and_saveexec_b64 s[2:3], vcc                             // 000000004630: BE82206A
	s_cbranch_execz 24                                         // 000000004634: BF880018 <dpp_shr_bc+0x98>
	s_load_dwordx4 s[0:3], s[0:1], 0x0                         // 000000004638: C00A0000 00000000
	v_ashrrev_i32_e32 v1, 31, v0                               // 000000004640: 2202009F
	v_lshlrev_b64 v[4:5], 2, v[0:1]                            // 000000004644: D28F0004 00020082
	s_waitcnt lgkmcnt(0)                                       // 00000000464C: BF8CC07F
	v_lshl_add_u64 v[6:7], s[2:3], 0, v[4:5]                   // 000000004650: D2080006 04110002
	global_load_dword v8, v[6:7], off offset:16                // 000000004658: DC508010 087F0006
	global_load_dwordx4 v[0:3], v[6:7], off                    // 000000004660: DC5C8000 007F0006
	v_lshl_add_u64 v[4:5], s[0:1], 0, v[4:5]                   // 000000004668: D2080004 04110000
	s_waitcnt vmcnt(1)                                         // 000000004670: BF8C0F71
	v_and_b32_e32 v6, 1, v8                                    // 000000004674: 260C1081
	s_waitcnt vmcnt(0)                                         // 000000004678: BF8C0F70
	v_cmp_ne_u32_e32 vcc, 0, v6                                // 00000000467C: 7D9A0C80
	s_and_saveexec_b64 s[20:21], vcc                           // 000000004680: BE94206A
	v_mov_b32_dpp v3, v0 row_shr:1 row_mask:0xf bank_mask:0xf bound_ctrl:1// 000000004684: 7E0602FA FF091100
	s_mov_b64 exec, s[20:21]                                   // 00000000468C: BEFE0114
	global_store_dword v[4:5], v3, off                         // 000000004690: DC708000 007F0304
	s_endpgm                                                   // 000000004698: BF810000
	s_nop 0                                                    // 00000000469C: BF800000
	s_nop 0                                                    // 0000000046A0: BF800000
	s_nop 0                                                    // 0000000046A4: BF800000
	s_nop 0                                                    // 0000000046A8: BF800000
	s_nop 0                                                    // 0000000046AC: BF800000
	s_nop 0                                                    // 0000000046B0: BF800000
	s_nop 0                                                    // 0000000046B4: BF800000
	s_nop 0                                                    // 0000000046B8: BF800000
	s_nop 0                                                    // 0000000046BC: BF800000
	s_nop 0                                                    // 0000000046C0: BF800000
	s_nop 0                                                    // 0000000046C4: BF800000
	s_nop 0                                                    // 0000000046C8: BF800000
	s_nop 0                                                    // 0000000046CC: BF800000
	s_nop 0                                                    // 0000000046D0: BF800000
	s_nop 0                                                    // 0000000046D4: BF800000
	s_nop 0                                                    // 0000000046D8: BF800000
	s_nop 0                                                    // 0000000046DC: BF800000
	s_nop 0                                                    // 0000000046E0: BF800000
	s_nop 0                                                    // 0000000046E4: BF800000
	s_nop 0                                                    // 0000000046E8: BF800000
	s_nop 0                                                    // 0000000046EC: BF800000
	s_nop 0                                                    // 0000000046F0: BF800000
	s_nop 0                                                    // 0000000046F4: BF800000
	s_nop 0                                                    // 0000000046F8: BF800000
	s_nop 0                                                    // 0000000046FC: BF800000

0000000000004700 <minimum3_f32>:
	s_load_dword s3, s[0:1], 0x2c                              // 000000004700: C00200C0 0000002C
	s_load_dword s4, s[0:1], 0x18                              // 000000004708: C0020100 00000018
	s_waitcnt lgkmcnt(0)                                       // 000000004710: BF8CC07F
	s_and_b32 s3, s3, 0xffff                                   // 000000004714: 8603FF03 0000FFFF
	s_mul_i32 s2, s2, s3                                       // 00000000471C: 92020302
	v_add_lshl_u32 v0, s2, v0, 3                               // 000000004720: D1FE0000 020E0002
	v_or_b32_e32 v1, 7, v0                                     // 000000004728: 28020087
	v_cmp_gt_i32_e32 vcc, s4, v1                               // 00000000472C: 7D880204
	s_and_saveexec_b64 s[2:3], vcc                             // 000000004730: BE82206A
	s_cbranch_execz 17                                         // 000000004734: BF880011 <minimum3_f32+0x7c>
	s_load_dwordx4 s[0:3], s[0:1], 0x0                         // 000000004738: C00A0000 00000000
	v_ashrrev_i32_e32 v1, 31, v0                               // 000000004740: 2202009F
	v_lshlrev_b64 v[4:5], 2, v[0:1]                            // 000000004744: D28F0004 00020082
	s_waitcnt lgkmcnt(0)                                       // 00000000474C: BF8CC07F
	v_lshl_add_u64 v[0:1], s[2:3], 0, v[4:5]                   // 000000004750: D2080000 04110002
	global_load_dwordx4 v[0:3], v[0:1], off                    // 000000004758: DC5C8000 007F0000
	v_lshl_add_u64 v[4:5], s[0:1], 0, v[4:5]                   // 000000004760: D2080004 04110000
	s_waitcnt vmcnt(0)                                         // 000000004768: BF8C0F70
	v_minimum3_f32 v3, v0, v1, v2                              // 00000000476C: D2A80003 040A0300
	global_store_dword v[4:5], v3, off                         // 000000004774: DC708000 007F0304
	s_endpgm                                                   // 00000000477C: BF810000
	s_nop 0                                                    // 000000004780: BF800000
	s_nop 0                                                    // 000000004784: BF800000
	s_nop 0                                                    // 000000004788: BF800000
	s_nop 0                                                    // 00000000478C: BF800000
	s_nop 0                                                    // 000000004790: BF800000
	s_nop 0                                                    // 000000004794: BF800000
	s_nop 0                                                    // 000000004798: BF800000
	s_nop 0                                                    // 00000000479C: BF800000
	s_nop 0                                                    // 0000000047A0: BF800000
	s_nop 0                                                    // 0000000047A4: BF800000
	s_nop 0                                                    // 0000000047A8: BF800000
	s_nop 0                                                    // 0000000047AC: BF800000
	s_nop 0                                                    // 0000000047B0: BF800000
	s_nop 0                                                    // 0000000047B4: BF800000
	s_nop 0                                                    // 0000000047B8: BF800000
	s_nop 0                                                    // 0000000047BC: BF800000
	s_nop 0                                                    // 0000000047C0: BF800000
	s_nop 0                                                    // 0000000047C4: BF800000
	s_nop 0                                                    // 0000000047C8: BF800000
	s_nop 0                                                    // 0000000047CC: BF800000
	s_nop 0                                                    // 0000000047D0: BF800000
	s_nop 0                                                    // 0000000047D4: BF800000
	s_nop 0                                                    // 0000000047D8: BF800000
	s_nop 0                                                    // 0000000047DC: BF800000
	s_nop 0                                                    // 0000000047E0: BF800000
	s_nop 0                                                    // 0000000047E4: BF800000
	s_nop 0                                                    // 0000000047E8: BF800000
	s_nop 0                                                    // 0000000047EC: BF800000
	s_nop 0                                                    // 0000000047F0: BF800000
	s_nop 0                                                    // 0000000047F4: BF800000
	s_nop 0                                                    // 0000000047F8: BF800000
	s_nop 0                                                    // 0000000047FC: BF800000

0000000000004800 <maximum3_f32>:
	s_load_dword s3, s[0:1], 0x2c                              // 000000004800: C00200C0 0000002C
	s_load_dword s4, s[0:1], 0x18                              // 000000004808: C0020100 00000018
	s_waitcnt lgkmcnt(0)                                       // 000000004810: BF8CC07F
	s_and_b32 s3, s3, 0xffff                                   // 000000004814: 8603FF03 0000FFFF
	s_mul_i32 s2, s2, s3                                       // 00000000481C: 92020302
	v_add_lshl_u32 v0, s2, v0, 3                               // 000000004820: D1FE0000 020E0002
	v_or_b32_e32 v1, 7, v0                                     // 000000004828: 28020087
	v_cmp_gt_i32_e32 vcc, s4, v1                               // 00000000482C: 7D880204
	s_and_saveexec_b64 s[2:3], vcc                             // 000000004830: BE82206A
	s_cbranch_execz 17                                         // 000000004834: BF880011 <maximum3_f32+0x7c>
	s_load_dwordx4 s[0:3], s[0:1], 0x0                         // 000000004838: C00A0000 00000000
	v_ashrrev_i32_e32 v1, 31, v0                               // 000000004840: 2202009F
	v_lshlrev_b64 v[4:5], 2, v[0:1]                            // 000000004844: D28F0004 00020082
	s_waitcnt lgkmcnt(0)                                       // 00000000484C: BF8CC07F
	v_lshl_add_u64 v[0:1], s[2:3], 0, v[4:5]                   // 000000004850: D2080000 04110002
	global_load_dwordx4 v[0:3], v[0:1], off                    // 000000004858: DC5C8000 007F0000
	v_lshl_add_u64 v[4:5], s[0:1], 0, v[4:5]                   // 000000004860: D2080004 04110000
	s_waitcnt vmcnt(0)                                         // 000000004868: BF8C0F70
	v_maximum3_f32 v3, v0, v1, v2                              // 00000000486C: D2A90003 040A0300
	global_store_dword v[4:5], v3, off                         // 000000004874: DC708000 007F0304
	s_endpgm                                                   // 00000000487C: BF810000
	s_nop 0                                                    // 000000004880: BF800000
	s_nop 0                                                    // 000000004884: BF800000
	s_nop 0                                                    // 000000004888: BF800000
	s_nop 0                                                    // 00000000488C: BF800000
	s_nop 0                                                    // 000000004890: BF800000
	s_nop 0                                                    // 000000004894: BF800000
	s_nop 0                                                    // 000000004898: BF800000
	s_nop 0                                                    // 00000000489C: BF800000
	s_nop 0                                                    // 0000000048A0: BF800000
	s_nop 0                                                    // 0000000048A4: BF800000
	s_nop 0                                                    // 0000000048A8: BF800000
	s_nop 0                                                    // 0000000048AC: BF800000
	s_nop 0                                                    // 0000000048B0: BF800000
	s_nop 0                                                    // 0000000048B4: BF800000
	s_nop 0                                                    // 0000000048B8: BF800000
	s_nop 0                                                    // 0000000048BC: BF800000
	s_nop 0                                                    // 0000000048C0: BF800000
	s_nop 0                                                    // 0000000048C4: BF800000
	s_nop 0                                                    // 0000000048C8: BF800000
	s_nop 0                                                    // 0000000048CC: BF800000
	s_nop 0                                                    // 0000000048D0: BF800000
	s_nop 0                                                    // 0000000048D4: BF800000
	s_nop 0                                                    // 0000000048D8: BF800000
	s_nop 0                                                    // 0000000048DC: BF800000
	s_nop 0                                                    // 0000000048E0: BF800000
	s_nop 0                                                    // 0000000048E4: BF800000
	s_nop 0                                                    // 0000000048E8: BF800000
	s_nop 0                                                    // 0000000048EC: BF800000
	s_nop 0                                                    // 0000000048F0: BF800000
	s_nop 0                                                    // 0000000048F4: BF800000
	s_nop 0                                                    // 0000000048F8: BF800000
	s_nop 0                                                    // 0000000048FC: BF800000

0000000000004900 <maximum3_f32_mods>:
	s_load_dword s3, s[0:1], 0x2c                              // 000000004900: C00200C0 0000002C
	s_load_dword s4, s[0:1], 0x18                              // 000000004908: C0020100 00000018
	s_waitcnt lgkmcnt(0)                                       // 000000004910: BF8CC07F
	s_and_b32 s3, s3, 0xffff                                   // 000000004914: 8603FF03 0000FFFF
	s_mul_i32 s2, s2, s3                                       // 00000000491C: 92020302
	v_add_lshl_u32 v0, s2, v0, 3                               // 000000004920: D1FE0000 020E0002
	v_or_b32_e32 v1, 7, v0                                     // 000000004928: 28020087
	v_cmp_gt_i32_e32 vcc, s4, v1                               // 00000000492C: 7D880204
	s_and_saveexec_b64 s[2:3], vcc                             // 000000004930: BE82206A
	s_cbranch_execz 17                                         // 000000004934: BF880011 <maximum3_f32_mods+0x7c>
	s_load_dwordx4 s[0:3], s[0:1], 0x0                         // 000000004938: C00A0000 00000000
	v_ashrrev_i32_e32 v1, 31, v0                               // 000000004940: 2202009F
	v_lshlrev_b64 v[4:5], 2, v[0:1]                            // 000000004944: D28F0004 00020082
	s_waitcnt lgkmcnt(0)                                       // 00000000494C: BF8CC07F
	v_lshl_add_u64 v[0:1], s[2:3], 0, v[4:5]                   // 000000004950: D2080000 04110002
	global_load_dwordx4 v[0:3], v[0:1], off                    // 000000004958: DC5C8000 007F0000
	v_lshl_add_u64 v[4:5], s[0:1], 0, v[4:5]                   // 000000004960: D2080004 04110000
	s_waitcnt vmcnt(0)                                         // 000000004968: BF8C0F70
	v_maximum3_f32 v3, -v0, |v1|, v2 clamp                     // 00000000496C: D2A98203 240A0300
	global_store_dword v[4:5], v3, off                         // 000000004974: DC708000 007F0304
	s_endpgm                                                   // 00000000497C: BF810000
	s_nop 0                                                    // 000000004980: BF800000
	s_nop 0                                                    // 000000004984: BF800000
	s_nop 0                                                    // 000000004988: BF800000
	s_nop 0                                                    // 00000000498C: BF800000
	s_nop 0                                                    // 000000004990: BF800000
	s_nop 0                                                    // 000000004994: BF800000
	s_nop 0                                                    // 000000004998: BF800000
	s_nop 0                                                    // 00000000499C: BF800000
	s_nop 0                                                    // 0000000049A0: BF800000
	s_nop 0                                                    // 0000000049A4: BF800000
	s_nop 0                                                    // 0000000049A8: BF800000
	s_nop 0                                                    // 0000000049AC: BF800000
	s_nop 0                                                    // 0000000049B0: BF800000
	s_nop 0                                                    // 0000000049B4: BF800000
	s_nop 0                                                    // 0000000049B8: BF800000
	s_nop 0                                                    // 0000000049BC: BF800000
	s_nop 0                                                    // 0000000049C0: BF800000
	s_nop 0                                                    // 0000000049C4: BF800000
	s_nop 0                                                    // 0000000049C8: BF800000
	s_nop 0                                                    // 0000000049CC: BF800000
	s_nop 0                                                    // 0000000049D0: BF800000
	s_nop 0                                                    // 0000000049D4: BF800000
	s_nop 0                                                    // 0000000049D8: BF800000
	s_nop 0                                                    // 0000000049DC: BF800000
	s_nop 0                                                    // 0000000049E0: BF800000
	s_nop 0                                                    // 0000000049E4: BF800000
	s_nop 0                                                    // 0000000049E8: BF800000
	s_nop 0                                                    // 0000000049EC: BF800000
	s_nop 0                                                    // 0000000049F0: BF800000
	s_nop 0                                                    // 0000000049F4: BF800000
	s_nop 0                                                    // 0000000049F8: BF800000
	s_nop 0                                                    // 0000000049FC: BF800000

0000000000004a00 <pk_minimum3_f16>:
	s_load_dword s3, s[0:1], 0x2c                              // 000000004A00: C00200C0 0000002C
	s_load_dword s4, s[0:1], 0x18                              // 000000004A08: C0020100 00000018
	s_waitcnt lgkmcnt(0)                                       // 000000004A10: BF8CC07F
	s_and_b32 s3, s3, 0xffff                                   // 000000004A14: 8603FF03 0000FFFF
	s_mul_i32 s2, s2, s3                                       // 000000004A1C: 92020302
	v_add_lshl_u32 v0, s2, v0, 3                               // 000000004A20: D1FE0000 020E0002
	v_or_b32_e32 v1, 7, v0                                     // 000000004A28: 28020087
	v_cmp_gt_i32_e32 vcc, s4, v1                               // 000000004A2C: 7D880204
	s_and_saveexec_b64 s[2:3], vcc                             // 000000004A30: BE82206A
	s_cbranch_execz 17                                         // 000000004A34: BF880011 <pk_minimum3_f16+0x7c>
	s_load_dwordx4 s[0:3], s[0:1], 0x0                         // 000000004A38: C00A0000 00000000
	v_ashrrev_i32_e32 v1, 31, v0                               // 000000004A40: 2202009F
	v_lshlrev_b64 v[4:5], 2, v[0:1]                            // 000000004A44: D28F0004 00020082
	s_waitcnt lgkmcnt(0)                                       // 000000004A4C: BF8CC07F
	v_lshl_add_u64 v[0:1], s[2:3], 0, v[4:5]                   // 000000004A50: D2080000 04110002
	global_load_dwordx4 v[0:3], v[0:1], off                    // 000000004A58: DC5C8000 007F0000
	v_lshl_add_u64 v[4:5], s[0:1], 0, v[4:5]                   // 000000004A60: D2080004 04110000
	s_waitcnt vmcnt(0)                                         // 000000004A68: BF8C0F70
	v_pk_minimum3_f16 v3, v0, v1, v2                           // 000000004A6C: D39B4003 1C0A0300
	global_store_dword v[4:5], v3, off                         // 000000004A74: DC708000 007F0304
	s_endpgm                                                   // 000000004A7C: BF810000
	s_nop 0                                                    // 000000004A80: BF800000
	s_nop 0                                                    // 000000004A84: BF800000
	s_nop 0                                                    // 000000004A88: BF800000
	s_nop 0                                                    // 000000004A8C: BF800000
	s_nop 0                                                    // 000000004A90: BF800000
	s_nop 0                                                    // 000000004A94: BF800000
	s_nop 0                                                    // 000000004A98: BF800000
	s_nop 0                                                    // 000000004A9C: BF800000
	s_nop 0                                                    // 000000004AA0: BF800000
	s_nop 0                                                    // 000000004AA4: BF800000
	s_nop 0                                                    // 000000004AA8: BF800000
	s_nop 0                                                    // 000000004AAC: BF800000
	s_nop 0                                                    // 000000004AB0: BF800000
	s_nop 0                                                    // 000000004AB4: BF800000
	s_nop 0                                                    // 000000004AB8: BF800000
	s_nop 0                                                    // 000000004ABC: BF800000
	s_nop 0                                                    // 000000004AC0: BF800000
	s_nop 0                                                    // 000000004AC4: BF800000
	s_nop 0                                                    // 000000004AC8: BF800000
	s_nop 0                                                    // 000000004ACC: BF800000
	s_nop 0                                                    // 000000004AD0: BF800000
	s_nop 0                                                    // 000000004AD4: BF800000
	s_nop 0                                                    // 000000004AD8: BF800000
	s_nop 0                                                    // 000000004ADC: BF800000
	s_nop 0                                                    // 000000004AE0: BF800000
	s_nop 0                                                    // 000000004AE4: BF800000
	s_nop 0                                                    // 000000004AE8: BF800000
	s_nop 0                                                    // 000000004AEC: BF800000
	s_nop 0                                                    // 000000004AF0: BF800000
	s_nop 0                                                    // 000000004AF4: BF800000
	s_nop 0                                                    // 000000004AF8: BF800000
	s_nop 0                                                    // 000000004AFC: BF800000

0000000000004b00 <pk_maximum3_f16>:
	s_load_dword s3, s[0:1], 0x2c                              // 000000004B00: C00200C0 0000002C
	s_load_dword s4, s[0:1], 0x18                              // 000000004B08: C0020100 00000018
	s_waitcnt lgkmcnt(0)                                       // 000000004B10: BF8CC07F
	s_and_b32 s3, s3, 0xffff                                   // 000000004B14: 8603FF03 0000FFFF
	s_mul_i32 s2, s2, s3                                       // 000000004B1C: 92020302
	v_add_lshl_u32 v0, s2, v0, 3                               // 000000004B20: D1FE0000 020E0002
	v_or_b32_e32 v1, 7, v0                                     // 000000004B28: 28020087
	v_cmp_gt_i32_e32 vcc, s4, v1                               // 000000004B2C: 7D880204
	s_and_saveexec_b64 s[2:3], vcc                             // 000000004B30: BE82206A
	s_cbranch_execz 17                                         // 000000004B34: BF880011 <pk_maximum3_f16+0x7c>
	s_load_dwordx4 s[0:3], s[0:1], 0x0                         // 000000004B38: C00A0000 00000000
	v_ashrrev_i32_e32 v1, 31, v0                               // 000000004B40: 2202009F
	v_lshlrev_b64 v[4:5], 2, v[0:1]                            // 000000004B44: D28F0004 00020082
	s_waitcnt lgkmcnt(0)                                       // 000000004B4C: BF8CC07F
	v_lshl_add_u64 v[0:1], s[2:3], 0, v[4:5]                   // 000000004B50: D2080000 04110002
	global_load_dwordx4 v[0:3], v[0:1], off                    // 000000004B58: DC5C8000 007F0000
	v_lshl_add_u64 v[4:5], s[0:1], 0, v[4:5]                   // 000000004B60: D2080004 04110000
	s_waitcnt vmcnt(0)                                         // 000000004B68: BF8C0F70
	v_pk_maximum3_f16 v3, v0, v1, v2                           // 000000004B6C: D39C4003 1C0A0300
	global_store_dword v[4:5], v3, off                         // 000000004B74: DC708000 007F0304
	s_endpgm                                                   // 000000004B7C: BF810000
	s_nop 0                                                    // 000000004B80: BF800000
	s_nop 0                                                    // 000000004B84: BF800000
	s_nop 0                                                    // 000000004B88: BF800000
	s_nop 0                                                    // 000000004B8C: BF800000
	s_nop 0                                                    // 000000004B90: BF800000
	s_nop 0                                                    // 000000004B94: BF800000
	s_nop 0                                                    // 000000004B98: BF800000
	s_nop 0                                                    // 000000004B9C: BF800000
	s_nop 0                                                    // 000000004BA0: BF800000
	s_nop 0                                                    // 000000004BA4: BF800000
	s_nop 0                                                    // 000000004BA8: BF800000
	s_nop 0                                                    // 000000004BAC: BF800000
	s_nop 0                                                    // 000000004BB0: BF800000
	s_nop 0                                                    // 000000004BB4: BF800000
	s_nop 0                                                    // 000000004BB8: BF800000
	s_nop 0                                                    // 000000004BBC: BF800000
	s_nop 0                                                    // 000000004BC0: BF800000
	s_nop 0                                                    // 000000004BC4: BF800000
	s_nop 0                                                    // 000000004BC8: BF800000
	s_nop 0                                                    // 000000004BCC: BF800000
	s_nop 0                                                    // 000000004BD0: BF800000
	s_nop 0                                                    // 000000004BD4: BF800000
	s_nop 0                                                    // 000000004BD8: BF800000
	s_nop 0                                                    // 000000004BDC: BF800000
	s_nop 0                                                    // 000000004BE0: BF800000
	s_nop 0                                                    // 000000004BE4: BF800000
	s_nop 0                                                    // 000000004BE8: BF800000
	s_nop 0                                                    // 000000004BEC: BF800000
	s_nop 0                                                    // 000000004BF0: BF800000
	s_nop 0                                                    // 000000004BF4: BF800000
	s_nop 0                                                    // 000000004BF8: BF800000
	s_nop 0                                                    // 000000004BFC: BF800000

0000000000004c00 <pk_maximum3_f16_sel>:
	s_load_dword s3, s[0:1], 0x2c                              // 000000004C00: C00200C0 0000002C
	s_load_dword s4, s[0:1], 0x18                              // 000000004C08: C0020100 00000018
	s_waitcnt lgkmcnt(0)                                       // 000000004C10: BF8CC07F
	s_and_b32 s3, s3, 0xffff                                   // 000000004C14: 8603FF03 0000FFFF
	s_mul_i32 s2, s2, s3                                       // 000000004C1C: 92020302
	v_add_lshl_u32 v0, s2, v0, 3                               // 000000004C20: D1FE0000 020E0002
	v_or_b32_e32 v1, 7, v0                                     // 000000004C28: 28020087
	v_cmp_gt_i32_e32 vcc, s4, v1                               // 000000004C2C: 7D880204
	s_and_saveexec_b64 s[2:3], vcc                             // 000000004C30: BE82206A
	s_cbranch_execz 17                                         // 000000004C34: BF880011 <pk_maximum3_f16_sel+0x7c>
	s_load_dwordx4 s[0:3], s[0:1], 0x0                         // 000000004C38: C00A0000 00000000
	v_ashrrev_i32_e32 v1, 31, v0                               // 000000004C40: 2202009F
	v_lshlrev_b64 v[4:5], 2, v[0:1]                            // 000000004C44: D28F0004 00020082
	s_waitcnt lgkmcnt(0)                                       // 000000004C4C: BF8CC07F
	v_lshl_add_u64 v[0:1], s[2:3], 0, v[4:5]                   // 000000004C50: D2080000 04110002
	global_load_dwordx4 v[0:3], v[0:1], off                    // 000000004C58: DC5C8000 007F0000
	v_lshl_add_u64 v[4:5], s[0:1], 0, v[4:5]                   // 000000004C60: D2080004 04110000
	s_waitcnt vmcnt(0)                                         // 000000004C68: BF8C0F70
	v_pk_maximum3_f16 v3, v0, v1, v2 op_sel:[1,0,0] op_sel_hi:[0,1,0] neg_lo:[0,1,0]// 000000004C6C: D39C0803 540A0300
	global_store_dword v[4:5], v3, off                         // 000000004C74: DC708000 007F0304
	s_endpgm                                                   // 000000004C7C: BF810000
	s_nop 0                                                    // 000000004C80: BF800000
	s_nop 0                                                    // 000000004C84: BF800000
	s_nop 0                                                    // 000000004C88: BF800000
	s_nop 0                                                    // 000000004C8C: BF800000
	s_nop 0                                                    // 000000004C90: BF800000
	s_nop 0                                                    // 000000004C94: BF800000
	s_nop 0                                                    // 000000004C98: BF800000
	s_nop 0                                                    // 000000004C9C: BF800000
	s_nop 0                                                    // 000000004CA0: BF800000
	s_nop 0                                                    // 000000004CA4: BF800000
	s_nop 0                                                    // 000000004CA8: BF800000
	s_nop 0                                                    // 000000004CAC: BF800000
	s_nop 0                                                    // 000000004CB0: BF800000
	s_nop 0                                                    // 000000004CB4: BF800000
	s_nop 0                                                    // 000000004CB8: BF800000
	s_nop 0                                                    // 000000004CBC: BF800000
	s_nop 0                                                    // 000000004CC0: BF800000
	s_nop 0                                                    // 000000004CC4: BF800000
	s_nop 0                                                    // 000000004CC8: BF800000
	s_nop 0                                                    // 000000004CCC: BF800000
	s_nop 0                                                    // 000000004CD0: BF800000
	s_nop 0                                                    // 000000004CD4: BF800000
	s_nop 0                                                    // 000000004CD8: BF800000
	s_nop 0                                                    // 000000004CDC: BF800000
	s_nop 0                                                    // 000000004CE0: BF800000
	s_nop 0                                                    // 000000004CE4: BF800000
	s_nop 0                                                    // 000000004CE8: BF800000
	s_nop 0                                                    // 000000004CEC: BF800000
	s_nop 0                                                    // 000000004CF0: BF800000
	s_nop 0                                                    // 000000004CF4: BF800000
	s_nop 0                                                    // 000000004CF8: BF800000
	s_nop 0                                                    // 000000004CFC: BF800000

0000000000004d00 <pk_fmac_f16>:
	s_load_dword s3, s[0:1], 0x2c                              // 000000004D00: C00200C0 0000002C
	s_load_dword s4, s[0:1], 0x18                              // 000000004D08: C0020100 00000018
	s_waitcnt lgkmcnt(0)                                       // 000000004D10: BF8CC07F
	s_and_b32 s3, s3, 0xffff                                   // 000000004D14: 8603FF03 0000FFFF
	s_mul_i32 s2, s2, s3                                       // 000000004D1C: 92020302
	v_add_lshl_u32 v0, s2, v0, 3                               // 000000004D20: D1FE0000 020E0002
	v_or_b32_e32 v1, 7, v0                                     // 000000004D28: 28020087
	v_cmp_gt_i32_e32 vcc, s4, v1                               // 000000004D2C: 7D880204
	s_and_saveexec_b64 s[2:3], vcc                             // 000000004D30: BE82206A
	s_cbranch_execz 18                                         // 000000004D34: BF880012 <pk_fmac_f16+0x80>
	s_load_dwordx4 s[0:3], s[0:1], 0x0                         // 000000004D38: C00A0000 00000000
	v_ashrrev_i32_e32 v1, 31, v0                               // 000000004D40: 2202009F
	v_lshlrev_b64 v[0:1], 2, v[0:1]                            // 000000004D44: D28F0000 00020082
	s_waitcnt lgkmcnt(0)                                       // 000000004D4C: BF8CC07F
	v_lshl_add_u64 v[2:3], s[2:3], 0, v[0:1]                   // 000000004D50: D2080002 04010002
	global_load_dword v6, v[2:3], off offset:12                // 000000004D58: DC50800C 067F0002
	global_load_dwordx2 v[4:5], v[2:3], off                    // 000000004D60: DC548000 047F0002
	v_lshl_add_u64 v[0:1], s[0:1], 0, v[0:1]                   // 000000004D68: D2080000 04010000
	s_waitcnt vmcnt(0)                                         // 000000004D70: BF8C0F70
	v_pk_fmac_f16_e32 v6, v4, v5                               // 000000004D74: 780C0B04
	global_store_dword v[0:1], v6, off                         // 000000004D78: DC708000 007F0600
	s_endpgm                                                   // 000000004D80: BF810000
	s_nop 0                                                    // 000000004D84: BF800000
	s_nop 0                                                    // 000000004D88: BF800000
	s_nop 0                                                    // 000000004D8C: BF800000
	s_nop 0                                                    // 000000004D90: BF800000
	s_nop 0                                                    // 000000004D94: BF800000
	s_nop 0                                                    // 000000004D98: BF800000
	s_nop 0                                                    // 000000004D9C: BF800000
	s_nop 0                                                    // 000000004DA0: BF800000
	s_nop 0                                                    // 000000004DA4: BF800000
	s_nop 0                                                    // 000000004DA8: BF800000
	s_nop 0                                                    // 000000004DAC: BF800000
	s_nop 0                                                    // 000000004DB0: BF800000
	s_nop 0                                                    // 000000004DB4: BF800000
	s_nop 0                                                    // 000000004DB8: BF800000
	s_nop 0                                                    // 000000004DBC: BF800000
	s_nop 0                                                    // 000000004DC0: BF800000
	s_nop 0                                                    // 000000004DC4: BF800000
	s_nop 0                                                    // 000000004DC8: BF800000
	s_nop 0                                                    // 000000004DCC: BF800000
	s_nop 0                                                    // 000000004DD0: BF800000
	s_nop 0                                                    // 000000004DD4: BF800000
	s_nop 0                                                    // 000000004DD8: BF800000
	s_nop 0                                                    // 000000004DDC: BF800000
	s_nop 0                                                    // 000000004DE0: BF800000
	s_nop 0                                                    // 000000004DE4: BF800000
	s_nop 0                                                    // 000000004DE8: BF800000
	s_nop 0                                                    // 000000004DEC: BF800000
	s_nop 0                                                    // 000000004DF0: BF800000
	s_nop 0                                                    // 000000004DF4: BF800000
	s_nop 0                                                    // 000000004DF8: BF800000
	s_nop 0                                                    // 000000004DFC: BF800000
	s_nop 0                                                    // 000000004E00: BF800000
	s_nop 0                                                    // 000000004E04: BF800000
	s_nop 0                                                    // 000000004E08: BF800000
	s_nop 0                                                    // 000000004E0C: BF800000
	s_nop 0                                                    // 000000004E10: BF800000
	s_nop 0                                                    // 000000004E14: BF800000
	s_nop 0                                                    // 000000004E18: BF800000
	s_nop 0                                                    // 000000004E1C: BF800000
	s_nop 0                                                    // 000000004E20: BF800000
	s_nop 0                                                    // 000000004E24: BF800000
	s_nop 0                                                    // 000000004E28: BF800000
	s_nop 0                                                    // 000000004E2C: BF800000
	s_nop 0                                                    // 000000004E30: BF800000
	s_nop 0                                                    // 000000004E34: BF800000
	s_nop 0                                                    // 000000004E38: BF800000
	s_nop 0                                                    // 000000004E3C: BF800000
	s_nop 0                                                    // 000000004E40: BF800000
	s_nop 0                                                    // 000000004E44: BF800000
	s_nop 0                                                    // 000000004E48: BF800000
	s_nop 0                                                    // 000000004E4C: BF800000
	s_nop 0                                                    // 000000004E50: BF800000
	s_nop 0                                                    // 000000004E54: BF800000
	s_nop 0                                                    // 000000004E58: BF800000
	s_nop 0                                                    // 000000004E5C: BF800000
	s_nop 0                                                    // 000000004E60: BF800000
	s_nop 0                                                    // 000000004E64: BF800000
	s_nop 0                                                    // 000000004E68: BF800000
	s_nop 0                                                    // 000000004E6C: BF800000
	s_nop 0                                                    // 000000004E70: BF800000
	s_nop 0                                                    // 000000004E74: BF800000
	s_nop 0                                                    // 000000004E78: BF800000
	s_nop 0                                                    // 000000004E7C: BF800000
	s_nop 0                                                    // 000000004E80: BF800000
	s_nop 0                                                    // 000000004E84: BF800000
	s_nop 0                                                    // 000000004E88: BF800000
	s_nop 0                                                    // 000000004E8C: BF800000
	s_nop 0                                                    // 000000004E90: BF800000
	s_nop 0                                                    // 000000004E94: BF800000
	s_nop 0                                                    // 000000004E98: BF800000
	s_nop 0                                                    // 000000004E9C: BF800000
	s_nop 0                                                    // 000000004EA0: BF800000
	s_nop 0                                                    // 000000004EA4: BF800000
	s_nop 0                                                    // 000000004EA8: BF800000
	s_nop 0                                                    // 000000004EAC: BF800000
	s_nop 0                                                    // 000000004EB0: BF800000
	s_nop 0                                                    // 000000004EB4: BF800000
	s_nop 0                                                    // 000000004EB8: BF800000
	s_nop 0                                                    // 000000004EBC: BF800000
	s_nop 0                                                    // 000000004EC0: BF800000
	s_nop 0                                                    // 000000004EC4: BF800000
	s_nop 0                                                    // 000000004EC8: BF800000
	s_nop 0                                                    // 000000004ECC: BF800000
	s_nop 0                                                    // 000000004ED0: BF800000
	s_nop 0                                                    // 000000004ED4: BF800000
	s_nop 0                                                    // 000000004ED8: BF800000
	s_nop 0                                                    // 000000004EDC: BF800000
	s_nop 0                                                    // 000000004EE0: BF800000
	s_nop 0                                                    // 000000004EE4: BF800000
	s_nop 0                                                    // 000000004EE8: BF800000
	s_nop 0                                                    // 000000004EEC: BF800000
	s_nop 0                                                    // 000000004EF0: BF800000
	s_nop 0                                                    // 000000004EF4: BF800000
	s_nop 0                                                    // 000000004EF8: BF800000
	s_nop 0                                                    // 000000004EFC: BF800000
	s_nop 0                                                    // 000000004F00: BF800000
	s_nop 0                                                    // 000000004F04: BF800000
	s_nop 0                                                    // 000000004F08: BF800000
	s_nop 0                                                    // 000000004F0C: BF800000
	s_nop 0                                                    // 000000004F10: BF800000
	s_nop 0                                                    // 000000004F14: BF800000
	s_nop 0                                                    // 000000004F18: BF800000
	s_nop 0                                                    // 000000004F1C: BF800000
	s_nop 0                                                    // 000000004F20: BF800000
	s_nop 0                                                    // 000000004F24: BF800000
	s_nop 0                                                    // 000000004F28: BF800000
	s_nop 0                                                    // 000000004F2C: BF800000
	s_nop 0                                                    // 000000004F30: BF800000
	s_nop 0                                                    // 000000004F34: BF800000
	s_nop 0                                                    // 000000004F38: BF800000
	s_nop 0                                                    // 000000004F3C: BF800000
	s_nop 0                                                    // 000000004F40: BF800000
	s_nop 0                                                    // 000000004F44: BF800000
	s_nop 0                                                    // 000000004F48: BF800000
	s_nop 0                                                    // 000000004F4C: BF800000
	s_nop 0                                                    // 000000004F50: BF800000
	s_nop 0                                                    // 000000004F54: BF800000
	s_nop 0                                                    // 000000004F58: BF800000
	s_nop 0                                                    // 000000004F5C: BF800000
	s_nop 0                                                    // 000000004F60: BF800000
	s_nop 0                                                    // 000000004F64: BF800000
	s_nop 0                                                    // 000000004F68: BF800000
	s_nop 0                                                    // 000000004F6C: BF800000
	s_nop 0                                                    // 000000004F70: BF800000
	s_nop 0                                                    // 000000004F74: BF800000
	s_nop 0                                                    // 000000004F78: BF800000
	s_nop 0                                                    // 000000004F7C: BF800000
	s_nop 0                                                    // 000000004F80: BF800000
	s_nop 0                                                    // 000000004F84: BF800000
	s_nop 0                                                    // 000000004F88: BF800000
	s_nop 0                                                    // 000000004F8C: BF800000
	s_nop 0                                                    // 000000004F90: BF800000
	s_nop 0                                                    // 000000004F94: BF800000
	s_nop 0                                                    // 000000004F98: BF800000
	s_nop 0                                                    // 000000004F9C: BF800000
	s_nop 0                                                    // 000000004FA0: BF800000
	s_nop 0                                                    // 000000004FA4: BF800000
	s_nop 0                                                    // 000000004FA8: BF800000
	s_nop 0                                                    // 000000004FAC: BF800000
	s_nop 0                                                    // 000000004FB0: BF800000
	s_nop 0                                                    // 000000004FB4: BF800000
	s_nop 0                                                    // 000000004FB8: BF800000
	s_nop 0                                                    // 000000004FBC: BF800000
	s_nop 0                                                    // 000000004FC0: BF800000
	s_nop 0                                                    // 000000004FC4: BF800000
	s_nop 0                                                    // 000000004FC8: BF800000
	s_nop 0                                                    // 000000004FCC: BF800000
	s_nop 0                                                    // 000000004FD0: BF800000
	s_nop 0                                                    // 000000004FD4: BF800000
	s_nop 0                                                    // 000000004FD8: BF800000
	s_nop 0                                                    // 000000004FDC: BF800000
	s_nop 0                                                    // 000000004FE0: BF800000
	s_nop 0                                                    // 000000004FE4: BF800000
	s_nop 0                                                    // 000000004FE8: BF800000
	s_nop 0                                                    // 000000004FEC: BF800000
	s_nop 0                                                    // 000000004FF0: BF800000
	s_nop 0                                                    // 000000004FF4: BF800000
	s_nop 0                                                    // 000000004FF8: BF800000
	s_nop 0                                                    // 000000004FFC: BF800000
	s_nop 0                                                    // 000000005000: BF800000
	s_nop 0                                                    // 000000005004: BF800000
	s_nop 0                                                    // 000000005008: BF800000
	s_nop 0                                                    // 00000000500C: BF800000
	s_nop 0                                                    // 000000005010: BF800000
	s_nop 0                                                    // 000000005014: BF800000
	s_nop 0                                                    // 000000005018: BF800000
	s_nop 0                                                    // 00000000501C: BF800000
	s_nop 0                                                    // 000000005020: BF800000
	s_nop 0                                                    // 000000005024: BF800000
	s_nop 0                                                    // 000000005028: BF800000
	s_nop 0                                                    // 00000000502C: BF800000
	s_nop 0                                                    // 000000005030: BF800000
	s_nop 0                                                    // 000000005034: BF800000
	s_nop 0                                                    // 000000005038: BF800000
	s_nop 0                                                    // 00000000503C: BF800000
	s_nop 0                                                    // 000000005040: BF800000
	s_nop 0                                                    // 000000005044: BF800000
	s_nop 0                                                    // 000000005048: BF800000
	s_nop 0                                                    // 00000000504C: BF800000
	s_nop 0                                                    // 000000005050: BF800000
	s_nop 0                                                    // 000000005054: BF800000
	s_nop 0                                                    // 000000005058: BF800000
	s_nop 0                                                    // 00000000505C: BF800000
	s_nop 0                                                    // 000000005060: BF800000
	s_nop 0                                                    // 000000005064: BF800000
	s_nop 0                                                    // 000000005068: BF800000
	s_nop 0                                                    // 00000000506C: BF800000
	s_nop 0                                                    // 000000005070: BF800000
	s_nop 0                                                    // 000000005074: BF800000
	s_nop 0                                                    // 000000005078: BF800000
	s_nop 0                                                    // 00000000507C: BF800000
	s_nop 0                                                    // 000000005080: BF800000
	s_nop 0                                                    // 000000005084: BF800000
	s_nop 0                                                    // 000000005088: BF800000
	s_nop 0                                                    // 00000000508C: BF800000
	s_nop 0                                                    // 000000005090: BF800000
	s_nop 0                                                    // 000000005094: BF800000
	s_nop 0                                                    // 000000005098: BF800000
	s_nop 0                                                    // 00000000509C: BF800000
	s_nop 0                                                    // 0000000050A0: BF800000
	s_nop 0                                                    // 0000000050A4: BF800000
	s_nop 0                                                    // 0000000050A8: BF800000
	s_nop 0                                                    // 0000000050AC: BF800000
	s_nop 0                                                    // 0000000050B0: BF800000
	s_nop 0                                                    // 0000000050B4: BF800000
	s_nop 0                                                    // 0000000050B8: BF800000
	s_nop 0                                                    // 0000000050BC: BF800000
	s_nop 0                                                    // 0000000050C0: BF800000
	s_nop 0                                                    // 0000000050C4: BF800000
	s_nop 0                                                    // 0000000050C8: BF800000
	s_nop 0                                                    // 0000000050CC: BF800000
	s_nop 0                                                    // 0000000050D0: BF800000
	s_nop 0                                                    // 0000000050D4: BF800000
	s_nop 0                                                    // 0000000050D8: BF800000
	s_nop 0                                                    // 0000000050DC: BF800000
	s_nop 0                                                    // 0000000050E0: BF800000
	s_nop 0                                                    // 0000000050E4: BF800000
	s_nop 0                                                    // 0000000050E8: BF800000
	s_nop 0                                                    // 0000000050EC: BF800000
	s_nop 0                                                    // 0000000050F0: BF800000
	s_nop 0                                                    // 0000000050F4: BF800000
	s_nop 0                                                    // 0000000050F8: BF800000
	s_nop 0                                                    // 0000000050FC: BF800000
	s_nop 0                                                    // 000000005100: BF800000
	s_nop 0                                                    // 000000005104: BF800000
	s_nop 0                                                    // 000000005108: BF800000
	s_nop 0                                                    // 00000000510C: BF800000
	s_nop 0                                                    // 000000005110: BF800000
	s_nop 0                                                    // 000000005114: BF800000
	s_nop 0                                                    // 000000005118: BF800000
	s_nop 0                                                    // 00000000511C: BF800000
	s_nop 0                                                    // 000000005120: BF800000
	s_nop 0                                                    // 000000005124: BF800000
	s_nop 0                                                    // 000000005128: BF800000
	s_nop 0                                                    // 00000000512C: BF800000
	s_nop 0                                                    // 000000005130: BF800000
	s_nop 0                                                    // 000000005134: BF800000
	s_nop 0                                                    // 000000005138: BF800000
	s_nop 0                                                    // 00000000513C: BF800000
	s_nop 0                                                    // 000000005140: BF800000
	s_nop 0                                                    // 000000005144: BF800000
	s_nop 0                                                    // 000000005148: BF800000
	s_nop 0                                                    // 00000000514C: BF800000
	s_nop 0                                                    // 000000005150: BF800000
	s_nop 0                                                    // 000000005154: BF800000
	s_nop 0                                                    // 000000005158: BF800000
	s_nop 0                                                    // 00000000515C: BF800000
	s_nop 0                                                    // 000000005160: BF800000
	s_nop 0                                                    // 000000005164: BF800000
	s_nop 0                                                    // 000000005168: BF800000
	s_nop 0                                                    // 00000000516C: BF800000
	s_nop 0                                                    // 000000005170: BF800000
	s_nop 0                                                    // 000000005174: BF800000
	s_nop 0                                                    // 000000005178: BF800000
	s_nop 0                                                    // 00000000517C: BF800000
	s_nop 0                                                    // 000000005180: BF800000
	s_nop 0                                                    // 000000005184: BF800000
	s_nop 0                                                    // 000000005188: BF800000
	s_nop 0                                                    // 00000000518C: BF800000
	s_nop 0                                                    // 000000005190: BF800000
	s_nop 0                                                    // 000000005194: BF800000
	s_nop 0                                                    // 000000005198: BF800000
	s_nop 0                                                    // 00000000519C: BF800000
	s_nop 0                                                    // 0000000051A0: BF800000
	s_nop 0                                                    // 0000000051A4: BF800000
	s_nop 0                                                    // 0000000051A8: BF800000
	s_nop 0                                                    // 0000000051AC: BF800000
	s_nop 0                                                    // 0000000051B0: BF800000
	s_nop 0                                                    // 0000000051B4: BF800000
	s_nop 0                                                    // 0000000051B8: BF800000
	s_nop 0                                                    // 0000000051BC: BF800000
