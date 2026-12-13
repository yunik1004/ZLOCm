
/data/gfx1250/memory.co:	file format elf64-amdgpu

Disassembly of section .text:

0000000000008300 <ds_rsub_rtn_u32>:
	s_clause 0x1                                               // 000000008300: BF850001
	s_load_b128 s[4:7], s[0:1], 0x0                            // 000000008304: F4004100 F8000000
	s_load_b64 s[2:3], s[0:1], 0x10                            // 00000000830C: F4002080 F8000010
	v_dual_mov_b32 v2, 0xdeadbeef :: v_dual_lshlrev_b32 v3, 2, v0// 000000008314: CA2200FF 02020082 DEADBEEF
	s_wait_kmcnt 0x0                                           // 000000008320: BFC70000
	global_load_b32 v1, v0, s[6:7] scale_offset                // 000000008324: EE050006 00010001 00000000
	s_wait_loadcnt 0x0                                         // 000000008330: BFC00000
	ds_store_b32 v3, v1                                        // 000000008334: D8340000 00000103
	s_wait_dscnt 0x0                                           // 00000000833C: BFC60000
	s_barrier_signal -1                                        // 000000008340: BE804EC1
	s_barrier_wait 0xffff                                      // 000000008344: BF94FFFF
	s_clause 0x1                                               // 000000008348: BF850001
	global_load_b32 v1, v0, s[2:3] scale_offset                // 00000000834C: EE050002 00010001 00000000
	global_load_b32 v4, v0, s[2:3] offset:1024 scale_offset    // 000000008358: EE050002 00010004 00040000
	s_wait_loadcnt 0x0                                         // 000000008364: BFC00000
	ds_rsub_rtn_u32 v2, v3, v1                                 // 000000008368: D8880000 02000103
	s_wait_dscnt 0x0                                           // 000000008370: BFC60000
	s_barrier_signal -1                                        // 000000008374: BE804EC1
	s_barrier_wait 0xffff                                      // 000000008378: BF94FFFF
	ds_load_b32 v3, v3                                         // 00000000837C: D8D80000 03000003
	s_wait_dscnt 0x0                                           // 000000008384: BFC60000
	global_store_b64 v0, v[2:3], s[4:5] scale_offset           // 000000008388: EE06C004 01010000 00000000
	s_endpgm                                                   // 000000008394: BFB00000
	s_nop 0                                                    // 000000008398: BF800000
	s_nop 0                                                    // 00000000839C: BF800000
	s_nop 0                                                    // 0000000083A0: BF800000
	s_nop 0                                                    // 0000000083A4: BF800000
	s_nop 0                                                    // 0000000083A8: BF800000
	s_nop 0                                                    // 0000000083AC: BF800000
	s_nop 0                                                    // 0000000083B0: BF800000
	s_nop 0                                                    // 0000000083B4: BF800000
	s_nop 0                                                    // 0000000083B8: BF800000
	s_nop 0                                                    // 0000000083BC: BF800000
	s_nop 0                                                    // 0000000083C0: BF800000
	s_nop 0                                                    // 0000000083C4: BF800000
	s_nop 0                                                    // 0000000083C8: BF800000
	s_nop 0                                                    // 0000000083CC: BF800000
	s_nop 0                                                    // 0000000083D0: BF800000
	s_nop 0                                                    // 0000000083D4: BF800000
	s_nop 0                                                    // 0000000083D8: BF800000
	s_nop 0                                                    // 0000000083DC: BF800000
	s_nop 0                                                    // 0000000083E0: BF800000
	s_nop 0                                                    // 0000000083E4: BF800000
	s_nop 0                                                    // 0000000083E8: BF800000
	s_nop 0                                                    // 0000000083EC: BF800000
	s_nop 0                                                    // 0000000083F0: BF800000
	s_nop 0                                                    // 0000000083F4: BF800000
	s_nop 0                                                    // 0000000083F8: BF800000
	s_nop 0                                                    // 0000000083FC: BF800000

0000000000008400 <ds_rsub_u32>:
	s_clause 0x1                                               // 000000008400: BF850001
	s_load_b128 s[4:7], s[0:1], 0x0                            // 000000008404: F4004100 F8000000
	s_load_b64 s[2:3], s[0:1], 0x10                            // 00000000840C: F4002080 F8000010
	v_dual_mov_b32 v2, 0xdeadbeef :: v_dual_lshlrev_b32 v3, 2, v0// 000000008414: CA2200FF 02020082 DEADBEEF
	s_wait_kmcnt 0x0                                           // 000000008420: BFC70000
	global_load_b32 v1, v0, s[6:7] scale_offset                // 000000008424: EE050006 00010001 00000000
	s_wait_loadcnt 0x0                                         // 000000008430: BFC00000
	ds_store_b32 v3, v1                                        // 000000008434: D8340000 00000103
	s_wait_dscnt 0x0                                           // 00000000843C: BFC60000
	s_barrier_signal -1                                        // 000000008440: BE804EC1
	s_barrier_wait 0xffff                                      // 000000008444: BF94FFFF
	s_clause 0x1                                               // 000000008448: BF850001
	global_load_b32 v1, v0, s[2:3] scale_offset                // 00000000844C: EE050002 00010001 00000000
	global_load_b32 v4, v0, s[2:3] offset:1024 scale_offset    // 000000008458: EE050002 00010004 00040000
	s_wait_loadcnt 0x0                                         // 000000008464: BFC00000
	ds_rsub_u32 v3, v1                                         // 000000008468: D8080000 00000103
	s_wait_dscnt 0x0                                           // 000000008470: BFC60000
	s_barrier_signal -1                                        // 000000008474: BE804EC1
	s_barrier_wait 0xffff                                      // 000000008478: BF94FFFF
	ds_load_b32 v3, v3                                         // 00000000847C: D8D80000 03000003
	s_wait_dscnt 0x0                                           // 000000008484: BFC60000
	global_store_b64 v0, v[2:3], s[4:5] scale_offset           // 000000008488: EE06C004 01010000 00000000
	s_endpgm                                                   // 000000008494: BFB00000
	s_nop 0                                                    // 000000008498: BF800000
	s_nop 0                                                    // 00000000849C: BF800000
	s_nop 0                                                    // 0000000084A0: BF800000
	s_nop 0                                                    // 0000000084A4: BF800000
	s_nop 0                                                    // 0000000084A8: BF800000
	s_nop 0                                                    // 0000000084AC: BF800000
	s_nop 0                                                    // 0000000084B0: BF800000
	s_nop 0                                                    // 0000000084B4: BF800000
	s_nop 0                                                    // 0000000084B8: BF800000
	s_nop 0                                                    // 0000000084BC: BF800000
	s_nop 0                                                    // 0000000084C0: BF800000
	s_nop 0                                                    // 0000000084C4: BF800000
	s_nop 0                                                    // 0000000084C8: BF800000
	s_nop 0                                                    // 0000000084CC: BF800000
	s_nop 0                                                    // 0000000084D0: BF800000
	s_nop 0                                                    // 0000000084D4: BF800000
	s_nop 0                                                    // 0000000084D8: BF800000
	s_nop 0                                                    // 0000000084DC: BF800000
	s_nop 0                                                    // 0000000084E0: BF800000
	s_nop 0                                                    // 0000000084E4: BF800000
	s_nop 0                                                    // 0000000084E8: BF800000
	s_nop 0                                                    // 0000000084EC: BF800000
	s_nop 0                                                    // 0000000084F0: BF800000
	s_nop 0                                                    // 0000000084F4: BF800000
	s_nop 0                                                    // 0000000084F8: BF800000
	s_nop 0                                                    // 0000000084FC: BF800000

0000000000008500 <ds_mskor_rtn_b32>:
	s_clause 0x1                                               // 000000008500: BF850001
	s_load_b128 s[4:7], s[0:1], 0x0                            // 000000008504: F4004100 F8000000
	s_load_b64 s[2:3], s[0:1], 0x10                            // 00000000850C: F4002080 F8000010
	v_dual_mov_b32 v2, 0xdeadbeef :: v_dual_lshlrev_b32 v3, 2, v0// 000000008514: CA2200FF 02020082 DEADBEEF
	s_wait_kmcnt 0x0                                           // 000000008520: BFC70000
	global_load_b32 v1, v0, s[6:7] scale_offset                // 000000008524: EE050006 00010001 00000000
	s_wait_loadcnt 0x0                                         // 000000008530: BFC00000
	ds_store_b32 v3, v1                                        // 000000008534: D8340000 00000103
	s_wait_dscnt 0x0                                           // 00000000853C: BFC60000
	s_barrier_signal -1                                        // 000000008540: BE804EC1
	s_barrier_wait 0xffff                                      // 000000008544: BF94FFFF
	s_clause 0x1                                               // 000000008548: BF850001
	global_load_b32 v1, v0, s[2:3] scale_offset                // 00000000854C: EE050002 00010001 00000000
	global_load_b32 v4, v0, s[2:3] offset:1024 scale_offset    // 000000008558: EE050002 00010004 00040000
	s_wait_loadcnt 0x0                                         // 000000008564: BFC00000
	ds_mskor_rtn_b32 v2, v3, v1, v4                            // 000000008568: D8B00000 02040103
	s_wait_dscnt 0x0                                           // 000000008570: BFC60000
	s_barrier_signal -1                                        // 000000008574: BE804EC1
	s_barrier_wait 0xffff                                      // 000000008578: BF94FFFF
	ds_load_b32 v3, v3                                         // 00000000857C: D8D80000 03000003
	s_wait_dscnt 0x0                                           // 000000008584: BFC60000
	global_store_b64 v0, v[2:3], s[4:5] scale_offset           // 000000008588: EE06C004 01010000 00000000
	s_endpgm                                                   // 000000008594: BFB00000
	s_nop 0                                                    // 000000008598: BF800000
	s_nop 0                                                    // 00000000859C: BF800000
	s_nop 0                                                    // 0000000085A0: BF800000
	s_nop 0                                                    // 0000000085A4: BF800000
	s_nop 0                                                    // 0000000085A8: BF800000
	s_nop 0                                                    // 0000000085AC: BF800000
	s_nop 0                                                    // 0000000085B0: BF800000
	s_nop 0                                                    // 0000000085B4: BF800000
	s_nop 0                                                    // 0000000085B8: BF800000
	s_nop 0                                                    // 0000000085BC: BF800000
	s_nop 0                                                    // 0000000085C0: BF800000
	s_nop 0                                                    // 0000000085C4: BF800000
	s_nop 0                                                    // 0000000085C8: BF800000
	s_nop 0                                                    // 0000000085CC: BF800000
	s_nop 0                                                    // 0000000085D0: BF800000
	s_nop 0                                                    // 0000000085D4: BF800000
	s_nop 0                                                    // 0000000085D8: BF800000
	s_nop 0                                                    // 0000000085DC: BF800000
	s_nop 0                                                    // 0000000085E0: BF800000
	s_nop 0                                                    // 0000000085E4: BF800000
	s_nop 0                                                    // 0000000085E8: BF800000
	s_nop 0                                                    // 0000000085EC: BF800000
	s_nop 0                                                    // 0000000085F0: BF800000
	s_nop 0                                                    // 0000000085F4: BF800000
	s_nop 0                                                    // 0000000085F8: BF800000
	s_nop 0                                                    // 0000000085FC: BF800000

0000000000008600 <ds_mskor_b32>:
	s_clause 0x1                                               // 000000008600: BF850001
	s_load_b128 s[4:7], s[0:1], 0x0                            // 000000008604: F4004100 F8000000
	s_load_b64 s[2:3], s[0:1], 0x10                            // 00000000860C: F4002080 F8000010
	v_dual_mov_b32 v2, 0xdeadbeef :: v_dual_lshlrev_b32 v3, 2, v0// 000000008614: CA2200FF 02020082 DEADBEEF
	s_wait_kmcnt 0x0                                           // 000000008620: BFC70000
	global_load_b32 v1, v0, s[6:7] scale_offset                // 000000008624: EE050006 00010001 00000000
	s_wait_loadcnt 0x0                                         // 000000008630: BFC00000
	ds_store_b32 v3, v1                                        // 000000008634: D8340000 00000103
	s_wait_dscnt 0x0                                           // 00000000863C: BFC60000
	s_barrier_signal -1                                        // 000000008640: BE804EC1
	s_barrier_wait 0xffff                                      // 000000008644: BF94FFFF
	s_clause 0x1                                               // 000000008648: BF850001
	global_load_b32 v1, v0, s[2:3] scale_offset                // 00000000864C: EE050002 00010001 00000000
	global_load_b32 v4, v0, s[2:3] offset:1024 scale_offset    // 000000008658: EE050002 00010004 00040000
	s_wait_loadcnt 0x0                                         // 000000008664: BFC00000
	ds_mskor_b32 v3, v1, v4                                    // 000000008668: D8300000 00040103
	s_wait_dscnt 0x0                                           // 000000008670: BFC60000
	s_barrier_signal -1                                        // 000000008674: BE804EC1
	s_barrier_wait 0xffff                                      // 000000008678: BF94FFFF
	ds_load_b32 v3, v3                                         // 00000000867C: D8D80000 03000003
	s_wait_dscnt 0x0                                           // 000000008684: BFC60000
	global_store_b64 v0, v[2:3], s[4:5] scale_offset           // 000000008688: EE06C004 01010000 00000000
	s_endpgm                                                   // 000000008694: BFB00000
	s_nop 0                                                    // 000000008698: BF800000
	s_nop 0                                                    // 00000000869C: BF800000
	s_nop 0                                                    // 0000000086A0: BF800000
	s_nop 0                                                    // 0000000086A4: BF800000
	s_nop 0                                                    // 0000000086A8: BF800000
	s_nop 0                                                    // 0000000086AC: BF800000
	s_nop 0                                                    // 0000000086B0: BF800000
	s_nop 0                                                    // 0000000086B4: BF800000
	s_nop 0                                                    // 0000000086B8: BF800000
	s_nop 0                                                    // 0000000086BC: BF800000
	s_nop 0                                                    // 0000000086C0: BF800000
	s_nop 0                                                    // 0000000086C4: BF800000
	s_nop 0                                                    // 0000000086C8: BF800000
	s_nop 0                                                    // 0000000086CC: BF800000
	s_nop 0                                                    // 0000000086D0: BF800000
	s_nop 0                                                    // 0000000086D4: BF800000
	s_nop 0                                                    // 0000000086D8: BF800000
	s_nop 0                                                    // 0000000086DC: BF800000
	s_nop 0                                                    // 0000000086E0: BF800000
	s_nop 0                                                    // 0000000086E4: BF800000
	s_nop 0                                                    // 0000000086E8: BF800000
	s_nop 0                                                    // 0000000086EC: BF800000
	s_nop 0                                                    // 0000000086F0: BF800000
	s_nop 0                                                    // 0000000086F4: BF800000
	s_nop 0                                                    // 0000000086F8: BF800000
	s_nop 0                                                    // 0000000086FC: BF800000

0000000000008700 <ds_min_rtn_f32>:
	s_clause 0x1                                               // 000000008700: BF850001
	s_load_b128 s[4:7], s[0:1], 0x0                            // 000000008704: F4004100 F8000000
	s_load_b64 s[2:3], s[0:1], 0x10                            // 00000000870C: F4002080 F8000010
	v_dual_mov_b32 v2, 0xdeadbeef :: v_dual_lshlrev_b32 v3, 2, v0// 000000008714: CA2200FF 02020082 DEADBEEF
	s_wait_kmcnt 0x0                                           // 000000008720: BFC70000
	global_load_b32 v1, v0, s[6:7] scale_offset                // 000000008724: EE050006 00010001 00000000
	s_wait_loadcnt 0x0                                         // 000000008730: BFC00000
	ds_store_b32 v3, v1                                        // 000000008734: D8340000 00000103
	s_wait_dscnt 0x0                                           // 00000000873C: BFC60000
	s_barrier_signal -1                                        // 000000008740: BE804EC1
	s_barrier_wait 0xffff                                      // 000000008744: BF94FFFF
	s_clause 0x1                                               // 000000008748: BF850001
	global_load_b32 v1, v0, s[2:3] scale_offset                // 00000000874C: EE050002 00010001 00000000
	global_load_b32 v4, v0, s[2:3] offset:1024 scale_offset    // 000000008758: EE050002 00010004 00040000
	s_wait_loadcnt 0x0                                         // 000000008764: BFC00000
	ds_min_num_rtn_f32 v2, v3, v1                              // 000000008768: D8C80000 02000103
	s_wait_dscnt 0x0                                           // 000000008770: BFC60000
	s_barrier_signal -1                                        // 000000008774: BE804EC1
	s_barrier_wait 0xffff                                      // 000000008778: BF94FFFF
	ds_load_b32 v3, v3                                         // 00000000877C: D8D80000 03000003
	s_wait_dscnt 0x0                                           // 000000008784: BFC60000
	global_store_b64 v0, v[2:3], s[4:5] scale_offset           // 000000008788: EE06C004 01010000 00000000
	s_endpgm                                                   // 000000008794: BFB00000
	s_nop 0                                                    // 000000008798: BF800000
	s_nop 0                                                    // 00000000879C: BF800000
	s_nop 0                                                    // 0000000087A0: BF800000
	s_nop 0                                                    // 0000000087A4: BF800000
	s_nop 0                                                    // 0000000087A8: BF800000
	s_nop 0                                                    // 0000000087AC: BF800000
	s_nop 0                                                    // 0000000087B0: BF800000
	s_nop 0                                                    // 0000000087B4: BF800000
	s_nop 0                                                    // 0000000087B8: BF800000
	s_nop 0                                                    // 0000000087BC: BF800000
	s_nop 0                                                    // 0000000087C0: BF800000
	s_nop 0                                                    // 0000000087C4: BF800000
	s_nop 0                                                    // 0000000087C8: BF800000
	s_nop 0                                                    // 0000000087CC: BF800000
	s_nop 0                                                    // 0000000087D0: BF800000
	s_nop 0                                                    // 0000000087D4: BF800000
	s_nop 0                                                    // 0000000087D8: BF800000
	s_nop 0                                                    // 0000000087DC: BF800000
	s_nop 0                                                    // 0000000087E0: BF800000
	s_nop 0                                                    // 0000000087E4: BF800000
	s_nop 0                                                    // 0000000087E8: BF800000
	s_nop 0                                                    // 0000000087EC: BF800000
	s_nop 0                                                    // 0000000087F0: BF800000
	s_nop 0                                                    // 0000000087F4: BF800000
	s_nop 0                                                    // 0000000087F8: BF800000
	s_nop 0                                                    // 0000000087FC: BF800000

0000000000008800 <ds_max_rtn_f32>:
	s_clause 0x1                                               // 000000008800: BF850001
	s_load_b128 s[4:7], s[0:1], 0x0                            // 000000008804: F4004100 F8000000
	s_load_b64 s[2:3], s[0:1], 0x10                            // 00000000880C: F4002080 F8000010
	v_dual_mov_b32 v2, 0xdeadbeef :: v_dual_lshlrev_b32 v3, 2, v0// 000000008814: CA2200FF 02020082 DEADBEEF
	s_wait_kmcnt 0x0                                           // 000000008820: BFC70000
	global_load_b32 v1, v0, s[6:7] scale_offset                // 000000008824: EE050006 00010001 00000000
	s_wait_loadcnt 0x0                                         // 000000008830: BFC00000
	ds_store_b32 v3, v1                                        // 000000008834: D8340000 00000103
	s_wait_dscnt 0x0                                           // 00000000883C: BFC60000
	s_barrier_signal -1                                        // 000000008840: BE804EC1
	s_barrier_wait 0xffff                                      // 000000008844: BF94FFFF
	s_clause 0x1                                               // 000000008848: BF850001
	global_load_b32 v1, v0, s[2:3] scale_offset                // 00000000884C: EE050002 00010001 00000000
	global_load_b32 v4, v0, s[2:3] offset:1024 scale_offset    // 000000008858: EE050002 00010004 00040000
	s_wait_loadcnt 0x0                                         // 000000008864: BFC00000
	ds_max_num_rtn_f32 v2, v3, v1                              // 000000008868: D8CC0000 02000103
	s_wait_dscnt 0x0                                           // 000000008870: BFC60000
	s_barrier_signal -1                                        // 000000008874: BE804EC1
	s_barrier_wait 0xffff                                      // 000000008878: BF94FFFF
	ds_load_b32 v3, v3                                         // 00000000887C: D8D80000 03000003
	s_wait_dscnt 0x0                                           // 000000008884: BFC60000
	global_store_b64 v0, v[2:3], s[4:5] scale_offset           // 000000008888: EE06C004 01010000 00000000
	s_endpgm                                                   // 000000008894: BFB00000
	s_nop 0                                                    // 000000008898: BF800000
	s_nop 0                                                    // 00000000889C: BF800000
	s_nop 0                                                    // 0000000088A0: BF800000
	s_nop 0                                                    // 0000000088A4: BF800000
	s_nop 0                                                    // 0000000088A8: BF800000
	s_nop 0                                                    // 0000000088AC: BF800000
	s_nop 0                                                    // 0000000088B0: BF800000
	s_nop 0                                                    // 0000000088B4: BF800000
	s_nop 0                                                    // 0000000088B8: BF800000
	s_nop 0                                                    // 0000000088BC: BF800000
	s_nop 0                                                    // 0000000088C0: BF800000
	s_nop 0                                                    // 0000000088C4: BF800000
	s_nop 0                                                    // 0000000088C8: BF800000
	s_nop 0                                                    // 0000000088CC: BF800000
	s_nop 0                                                    // 0000000088D0: BF800000
	s_nop 0                                                    // 0000000088D4: BF800000
	s_nop 0                                                    // 0000000088D8: BF800000
	s_nop 0                                                    // 0000000088DC: BF800000
	s_nop 0                                                    // 0000000088E0: BF800000
	s_nop 0                                                    // 0000000088E4: BF800000
	s_nop 0                                                    // 0000000088E8: BF800000
	s_nop 0                                                    // 0000000088EC: BF800000
	s_nop 0                                                    // 0000000088F0: BF800000
	s_nop 0                                                    // 0000000088F4: BF800000
	s_nop 0                                                    // 0000000088F8: BF800000
	s_nop 0                                                    // 0000000088FC: BF800000

0000000000008900 <ds_max_f32>:
	s_clause 0x1                                               // 000000008900: BF850001
	s_load_b128 s[4:7], s[0:1], 0x0                            // 000000008904: F4004100 F8000000
	s_load_b64 s[2:3], s[0:1], 0x10                            // 00000000890C: F4002080 F8000010
	v_dual_mov_b32 v2, 0xdeadbeef :: v_dual_lshlrev_b32 v3, 2, v0// 000000008914: CA2200FF 02020082 DEADBEEF
	s_wait_kmcnt 0x0                                           // 000000008920: BFC70000
	global_load_b32 v1, v0, s[6:7] scale_offset                // 000000008924: EE050006 00010001 00000000
	s_wait_loadcnt 0x0                                         // 000000008930: BFC00000
	ds_store_b32 v3, v1                                        // 000000008934: D8340000 00000103
	s_wait_dscnt 0x0                                           // 00000000893C: BFC60000
	s_barrier_signal -1                                        // 000000008940: BE804EC1
	s_barrier_wait 0xffff                                      // 000000008944: BF94FFFF
	s_clause 0x1                                               // 000000008948: BF850001
	global_load_b32 v1, v0, s[2:3] scale_offset                // 00000000894C: EE050002 00010001 00000000
	global_load_b32 v4, v0, s[2:3] offset:1024 scale_offset    // 000000008958: EE050002 00010004 00040000
	s_wait_loadcnt 0x0                                         // 000000008964: BFC00000
	ds_max_num_f32 v3, v1                                      // 000000008968: D84C0000 00000103
	s_wait_dscnt 0x0                                           // 000000008970: BFC60000
	s_barrier_signal -1                                        // 000000008974: BE804EC1
	s_barrier_wait 0xffff                                      // 000000008978: BF94FFFF
	ds_load_b32 v3, v3                                         // 00000000897C: D8D80000 03000003
	s_wait_dscnt 0x0                                           // 000000008984: BFC60000
	global_store_b64 v0, v[2:3], s[4:5] scale_offset           // 000000008988: EE06C004 01010000 00000000
	s_endpgm                                                   // 000000008994: BFB00000
	s_nop 0                                                    // 000000008998: BF800000
	s_nop 0                                                    // 00000000899C: BF800000
	s_nop 0                                                    // 0000000089A0: BF800000
	s_nop 0                                                    // 0000000089A4: BF800000
	s_nop 0                                                    // 0000000089A8: BF800000
	s_nop 0                                                    // 0000000089AC: BF800000
	s_nop 0                                                    // 0000000089B0: BF800000
	s_nop 0                                                    // 0000000089B4: BF800000
	s_nop 0                                                    // 0000000089B8: BF800000
	s_nop 0                                                    // 0000000089BC: BF800000
	s_nop 0                                                    // 0000000089C0: BF800000
	s_nop 0                                                    // 0000000089C4: BF800000
	s_nop 0                                                    // 0000000089C8: BF800000
	s_nop 0                                                    // 0000000089CC: BF800000
	s_nop 0                                                    // 0000000089D0: BF800000
	s_nop 0                                                    // 0000000089D4: BF800000
	s_nop 0                                                    // 0000000089D8: BF800000
	s_nop 0                                                    // 0000000089DC: BF800000
	s_nop 0                                                    // 0000000089E0: BF800000
	s_nop 0                                                    // 0000000089E4: BF800000
	s_nop 0                                                    // 0000000089E8: BF800000
	s_nop 0                                                    // 0000000089EC: BF800000
	s_nop 0                                                    // 0000000089F0: BF800000
	s_nop 0                                                    // 0000000089F4: BF800000
	s_nop 0                                                    // 0000000089F8: BF800000
	s_nop 0                                                    // 0000000089FC: BF800000

0000000000008a00 <ds_pk_add_rtn_f16>:
	s_clause 0x1                                               // 000000008A00: BF850001
	s_load_b128 s[4:7], s[0:1], 0x0                            // 000000008A04: F4004100 F8000000
	s_load_b64 s[2:3], s[0:1], 0x10                            // 000000008A0C: F4002080 F8000010
	v_dual_mov_b32 v2, 0xdeadbeef :: v_dual_lshlrev_b32 v3, 2, v0// 000000008A14: CA2200FF 02020082 DEADBEEF
	s_wait_kmcnt 0x0                                           // 000000008A20: BFC70000
	global_load_b32 v1, v0, s[6:7] scale_offset                // 000000008A24: EE050006 00010001 00000000
	s_wait_loadcnt 0x0                                         // 000000008A30: BFC00000
	ds_store_b32 v3, v1                                        // 000000008A34: D8340000 00000103
	s_wait_dscnt 0x0                                           // 000000008A3C: BFC60000
	s_barrier_signal -1                                        // 000000008A40: BE804EC1
	s_barrier_wait 0xffff                                      // 000000008A44: BF94FFFF
	s_clause 0x1                                               // 000000008A48: BF850001
	global_load_b32 v1, v0, s[2:3] scale_offset                // 000000008A4C: EE050002 00010001 00000000
	global_load_b32 v4, v0, s[2:3] offset:1024 scale_offset    // 000000008A58: EE050002 00010004 00040000
	s_wait_loadcnt 0x0                                         // 000000008A64: BFC00000
	ds_pk_add_rtn_f16 v2, v3, v1                               // 000000008A68: DAA80000 02000103
	s_wait_dscnt 0x0                                           // 000000008A70: BFC60000
	s_barrier_signal -1                                        // 000000008A74: BE804EC1
	s_barrier_wait 0xffff                                      // 000000008A78: BF94FFFF
	ds_load_b32 v3, v3                                         // 000000008A7C: D8D80000 03000003
	s_wait_dscnt 0x0                                           // 000000008A84: BFC60000
	global_store_b64 v0, v[2:3], s[4:5] scale_offset           // 000000008A88: EE06C004 01010000 00000000
	s_endpgm                                                   // 000000008A94: BFB00000
	s_nop 0                                                    // 000000008A98: BF800000
	s_nop 0                                                    // 000000008A9C: BF800000
	s_nop 0                                                    // 000000008AA0: BF800000
	s_nop 0                                                    // 000000008AA4: BF800000
	s_nop 0                                                    // 000000008AA8: BF800000
	s_nop 0                                                    // 000000008AAC: BF800000
	s_nop 0                                                    // 000000008AB0: BF800000
	s_nop 0                                                    // 000000008AB4: BF800000
	s_nop 0                                                    // 000000008AB8: BF800000
	s_nop 0                                                    // 000000008ABC: BF800000
	s_nop 0                                                    // 000000008AC0: BF800000
	s_nop 0                                                    // 000000008AC4: BF800000
	s_nop 0                                                    // 000000008AC8: BF800000
	s_nop 0                                                    // 000000008ACC: BF800000
	s_nop 0                                                    // 000000008AD0: BF800000
	s_nop 0                                                    // 000000008AD4: BF800000
	s_nop 0                                                    // 000000008AD8: BF800000
	s_nop 0                                                    // 000000008ADC: BF800000
	s_nop 0                                                    // 000000008AE0: BF800000
	s_nop 0                                                    // 000000008AE4: BF800000
	s_nop 0                                                    // 000000008AE8: BF800000
	s_nop 0                                                    // 000000008AEC: BF800000
	s_nop 0                                                    // 000000008AF0: BF800000
	s_nop 0                                                    // 000000008AF4: BF800000
	s_nop 0                                                    // 000000008AF8: BF800000
	s_nop 0                                                    // 000000008AFC: BF800000

0000000000008b00 <ds_pk_add_bf16>:
	s_clause 0x1                                               // 000000008B00: BF850001
	s_load_b128 s[4:7], s[0:1], 0x0                            // 000000008B04: F4004100 F8000000
	s_load_b64 s[2:3], s[0:1], 0x10                            // 000000008B0C: F4002080 F8000010
	v_dual_mov_b32 v2, 0xdeadbeef :: v_dual_lshlrev_b32 v3, 2, v0// 000000008B14: CA2200FF 02020082 DEADBEEF
	s_wait_kmcnt 0x0                                           // 000000008B20: BFC70000
	global_load_b32 v1, v0, s[6:7] scale_offset                // 000000008B24: EE050006 00010001 00000000
	s_wait_loadcnt 0x0                                         // 000000008B30: BFC00000
	ds_store_b32 v3, v1                                        // 000000008B34: D8340000 00000103
	s_wait_dscnt 0x0                                           // 000000008B3C: BFC60000
	s_barrier_signal -1                                        // 000000008B40: BE804EC1
	s_barrier_wait 0xffff                                      // 000000008B44: BF94FFFF
	s_clause 0x1                                               // 000000008B48: BF850001
	global_load_b32 v1, v0, s[2:3] scale_offset                // 000000008B4C: EE050002 00010001 00000000
	global_load_b32 v4, v0, s[2:3] offset:1024 scale_offset    // 000000008B58: EE050002 00010004 00040000
	s_wait_loadcnt 0x0                                         // 000000008B64: BFC00000
	ds_pk_add_bf16 v3, v1                                      // 000000008B68: DA6C0000 00000103
	s_wait_dscnt 0x0                                           // 000000008B70: BFC60000
	s_barrier_signal -1                                        // 000000008B74: BE804EC1
	s_barrier_wait 0xffff                                      // 000000008B78: BF94FFFF
	ds_load_b32 v3, v3                                         // 000000008B7C: D8D80000 03000003
	s_wait_dscnt 0x0                                           // 000000008B84: BFC60000
	global_store_b64 v0, v[2:3], s[4:5] scale_offset           // 000000008B88: EE06C004 01010000 00000000
	s_endpgm                                                   // 000000008B94: BFB00000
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

0000000000008c00 <ds_pk_add_rtn_bf16>:
	s_clause 0x1                                               // 000000008C00: BF850001
	s_load_b128 s[4:7], s[0:1], 0x0                            // 000000008C04: F4004100 F8000000
	s_load_b64 s[2:3], s[0:1], 0x10                            // 000000008C0C: F4002080 F8000010
	v_dual_mov_b32 v2, 0xdeadbeef :: v_dual_lshlrev_b32 v3, 2, v0// 000000008C14: CA2200FF 02020082 DEADBEEF
	s_wait_kmcnt 0x0                                           // 000000008C20: BFC70000
	global_load_b32 v1, v0, s[6:7] scale_offset                // 000000008C24: EE050006 00010001 00000000
	s_wait_loadcnt 0x0                                         // 000000008C30: BFC00000
	ds_store_b32 v3, v1                                        // 000000008C34: D8340000 00000103
	s_wait_dscnt 0x0                                           // 000000008C3C: BFC60000
	s_barrier_signal -1                                        // 000000008C40: BE804EC1
	s_barrier_wait 0xffff                                      // 000000008C44: BF94FFFF
	s_clause 0x1                                               // 000000008C48: BF850001
	global_load_b32 v1, v0, s[2:3] scale_offset                // 000000008C4C: EE050002 00010001 00000000
	global_load_b32 v4, v0, s[2:3] offset:1024 scale_offset    // 000000008C58: EE050002 00010004 00040000
	s_wait_loadcnt 0x0                                         // 000000008C64: BFC00000
	ds_pk_add_rtn_bf16 v2, v3, v1                              // 000000008C68: DAAC0000 02000103
	s_wait_dscnt 0x0                                           // 000000008C70: BFC60000
	s_barrier_signal -1                                        // 000000008C74: BE804EC1
	s_barrier_wait 0xffff                                      // 000000008C78: BF94FFFF
	ds_load_b32 v3, v3                                         // 000000008C7C: D8D80000 03000003
	s_wait_dscnt 0x0                                           // 000000008C84: BFC60000
	global_store_b64 v0, v[2:3], s[4:5] scale_offset           // 000000008C88: EE06C004 01010000 00000000
	s_endpgm                                                   // 000000008C94: BFB00000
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

0000000000008d00 <ds_rsub_rtn_u64>:
	s_clause 0x1                                               // 000000008D00: BF850001
	s_load_b128 s[4:7], s[0:1], 0x0                            // 000000008D04: F4004100 F8000000
	s_load_b64 s[2:3], s[0:1], 0x10                            // 000000008D0C: F4002080 F8000010
	v_lshlrev_b32_e32 v1, 3, v0                                // 000000008D14: 30020083
	s_wait_kmcnt 0x0                                           // 000000008D18: BFC70000
	global_load_b64 v[2:3], v0, s[6:7] scale_offset            // 000000008D1C: EE054006 00010002 00000000
	s_wait_loadcnt 0x0                                         // 000000008D28: BFC00000
	ds_store_b64 v1, v[2:3]                                    // 000000008D2C: D9340000 00000201
	s_wait_dscnt 0x0                                           // 000000008D34: BFC60000
	s_barrier_signal -1                                        // 000000008D38: BE804EC1
	s_barrier_wait 0xffff                                      // 000000008D3C: BF94FFFF
	s_clause 0x1                                               // 000000008D40: BF850001
	global_load_b64 v[4:5], v0, s[2:3] scale_offset            // 000000008D44: EE054002 00010004 00000000
	global_load_b64 v[6:7], v0, s[2:3] offset:2048 scale_offset// 000000008D50: EE054002 00010006 00080000
	v_mov_b64_e32 v[2:3], lit64(0xdeadbeefdeadbeef)            // 000000008D5C: 7E043AFE DEADBEEF DEADBEEF
	s_wait_loadcnt 0x0                                         // 000000008D68: BFC00000
	ds_rsub_rtn_u64 v[2:3], v1, v[4:5]                         // 000000008D6C: D9880000 02000401
	s_wait_dscnt 0x0                                           // 000000008D74: BFC60000
	s_barrier_signal -1                                        // 000000008D78: BE804EC1
	s_barrier_wait 0xffff                                      // 000000008D7C: BF94FFFF
	ds_load_b64 v[4:5], v1                                     // 000000008D80: D9D80000 04000001
	s_wait_dscnt 0x0                                           // 000000008D88: BFC60000
	global_store_b128 v0, v[2:5], s[4:5] scale_offset          // 000000008D8C: EE074004 01010000 00000000
	s_endpgm                                                   // 000000008D98: BFB00000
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

0000000000008e00 <ds_inc_rtn_u64>:
	s_clause 0x1                                               // 000000008E00: BF850001
	s_load_b128 s[4:7], s[0:1], 0x0                            // 000000008E04: F4004100 F8000000
	s_load_b64 s[2:3], s[0:1], 0x10                            // 000000008E0C: F4002080 F8000010
	v_lshlrev_b32_e32 v1, 3, v0                                // 000000008E14: 30020083
	s_wait_kmcnt 0x0                                           // 000000008E18: BFC70000
	global_load_b64 v[2:3], v0, s[6:7] scale_offset            // 000000008E1C: EE054006 00010002 00000000
	s_wait_loadcnt 0x0                                         // 000000008E28: BFC00000
	ds_store_b64 v1, v[2:3]                                    // 000000008E2C: D9340000 00000201
	s_wait_dscnt 0x0                                           // 000000008E34: BFC60000
	s_barrier_signal -1                                        // 000000008E38: BE804EC1
	s_barrier_wait 0xffff                                      // 000000008E3C: BF94FFFF
	s_clause 0x1                                               // 000000008E40: BF850001
	global_load_b64 v[4:5], v0, s[2:3] scale_offset            // 000000008E44: EE054002 00010004 00000000
	global_load_b64 v[6:7], v0, s[2:3] offset:2048 scale_offset// 000000008E50: EE054002 00010006 00080000
	v_mov_b64_e32 v[2:3], lit64(0xdeadbeefdeadbeef)            // 000000008E5C: 7E043AFE DEADBEEF DEADBEEF
	s_wait_loadcnt 0x0                                         // 000000008E68: BFC00000
	ds_inc_rtn_u64 v[2:3], v1, v[4:5]                          // 000000008E6C: D98C0000 02000401
	s_wait_dscnt 0x0                                           // 000000008E74: BFC60000
	s_barrier_signal -1                                        // 000000008E78: BE804EC1
	s_barrier_wait 0xffff                                      // 000000008E7C: BF94FFFF
	ds_load_b64 v[4:5], v1                                     // 000000008E80: D9D80000 04000001
	s_wait_dscnt 0x0                                           // 000000008E88: BFC60000
	global_store_b128 v0, v[2:5], s[4:5] scale_offset          // 000000008E8C: EE074004 01010000 00000000
	s_endpgm                                                   // 000000008E98: BFB00000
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

0000000000008f00 <ds_dec_rtn_u64>:
	s_clause 0x1                                               // 000000008F00: BF850001
	s_load_b128 s[4:7], s[0:1], 0x0                            // 000000008F04: F4004100 F8000000
	s_load_b64 s[2:3], s[0:1], 0x10                            // 000000008F0C: F4002080 F8000010
	v_lshlrev_b32_e32 v1, 3, v0                                // 000000008F14: 30020083
	s_wait_kmcnt 0x0                                           // 000000008F18: BFC70000
	global_load_b64 v[2:3], v0, s[6:7] scale_offset            // 000000008F1C: EE054006 00010002 00000000
	s_wait_loadcnt 0x0                                         // 000000008F28: BFC00000
	ds_store_b64 v1, v[2:3]                                    // 000000008F2C: D9340000 00000201
	s_wait_dscnt 0x0                                           // 000000008F34: BFC60000
	s_barrier_signal -1                                        // 000000008F38: BE804EC1
	s_barrier_wait 0xffff                                      // 000000008F3C: BF94FFFF
	s_clause 0x1                                               // 000000008F40: BF850001
	global_load_b64 v[4:5], v0, s[2:3] scale_offset            // 000000008F44: EE054002 00010004 00000000
	global_load_b64 v[6:7], v0, s[2:3] offset:2048 scale_offset// 000000008F50: EE054002 00010006 00080000
	v_mov_b64_e32 v[2:3], lit64(0xdeadbeefdeadbeef)            // 000000008F5C: 7E043AFE DEADBEEF DEADBEEF
	s_wait_loadcnt 0x0                                         // 000000008F68: BFC00000
	ds_dec_rtn_u64 v[2:3], v1, v[4:5]                          // 000000008F6C: D9900000 02000401
	s_wait_dscnt 0x0                                           // 000000008F74: BFC60000
	s_barrier_signal -1                                        // 000000008F78: BE804EC1
	s_barrier_wait 0xffff                                      // 000000008F7C: BF94FFFF
	ds_load_b64 v[4:5], v1                                     // 000000008F80: D9D80000 04000001
	s_wait_dscnt 0x0                                           // 000000008F88: BFC60000
	global_store_b128 v0, v[2:5], s[4:5] scale_offset          // 000000008F8C: EE074004 01010000 00000000
	s_endpgm                                                   // 000000008F98: BFB00000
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

0000000000009000 <ds_dec_u64>:
	s_clause 0x1                                               // 000000009000: BF850001
	s_load_b128 s[4:7], s[0:1], 0x0                            // 000000009004: F4004100 F8000000
	s_load_b64 s[2:3], s[0:1], 0x10                            // 00000000900C: F4002080 F8000010
	v_lshlrev_b32_e32 v1, 3, v0                                // 000000009014: 30020083
	s_wait_kmcnt 0x0                                           // 000000009018: BFC70000
	global_load_b64 v[2:3], v0, s[6:7] scale_offset            // 00000000901C: EE054006 00010002 00000000
	s_wait_loadcnt 0x0                                         // 000000009028: BFC00000
	ds_store_b64 v1, v[2:3]                                    // 00000000902C: D9340000 00000201
	s_wait_dscnt 0x0                                           // 000000009034: BFC60000
	s_barrier_signal -1                                        // 000000009038: BE804EC1
	s_barrier_wait 0xffff                                      // 00000000903C: BF94FFFF
	s_clause 0x1                                               // 000000009040: BF850001
	global_load_b64 v[4:5], v0, s[2:3] scale_offset            // 000000009044: EE054002 00010004 00000000
	global_load_b64 v[6:7], v0, s[2:3] offset:2048 scale_offset// 000000009050: EE054002 00010006 00080000
	v_mov_b64_e32 v[2:3], lit64(0xdeadbeefdeadbeef)            // 00000000905C: 7E043AFE DEADBEEF DEADBEEF
	s_wait_loadcnt 0x0                                         // 000000009068: BFC00000
	ds_dec_u64 v1, v[4:5]                                      // 00000000906C: D9100000 00000401
	s_wait_dscnt 0x0                                           // 000000009074: BFC60000
	s_barrier_signal -1                                        // 000000009078: BE804EC1
	s_barrier_wait 0xffff                                      // 00000000907C: BF94FFFF
	ds_load_b64 v[4:5], v1                                     // 000000009080: D9D80000 04000001
	s_wait_dscnt 0x0                                           // 000000009088: BFC60000
	global_store_b128 v0, v[2:5], s[4:5] scale_offset          // 00000000908C: EE074004 01010000 00000000
	s_endpgm                                                   // 000000009098: BFB00000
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

0000000000009100 <ds_mskor_rtn_b64>:
	s_clause 0x1                                               // 000000009100: BF850001
	s_load_b128 s[4:7], s[0:1], 0x0                            // 000000009104: F4004100 F8000000
	s_load_b64 s[2:3], s[0:1], 0x10                            // 00000000910C: F4002080 F8000010
	v_lshlrev_b32_e32 v1, 3, v0                                // 000000009114: 30020083
	s_wait_kmcnt 0x0                                           // 000000009118: BFC70000
	global_load_b64 v[2:3], v0, s[6:7] scale_offset            // 00000000911C: EE054006 00010002 00000000
	s_wait_loadcnt 0x0                                         // 000000009128: BFC00000
	ds_store_b64 v1, v[2:3]                                    // 00000000912C: D9340000 00000201
	s_wait_dscnt 0x0                                           // 000000009134: BFC60000
	s_barrier_signal -1                                        // 000000009138: BE804EC1
	s_barrier_wait 0xffff                                      // 00000000913C: BF94FFFF
	s_clause 0x1                                               // 000000009140: BF850001
	global_load_b64 v[4:5], v0, s[2:3] scale_offset            // 000000009144: EE054002 00010004 00000000
	global_load_b64 v[6:7], v0, s[2:3] offset:2048 scale_offset// 000000009150: EE054002 00010006 00080000
	v_mov_b64_e32 v[2:3], lit64(0xdeadbeefdeadbeef)            // 00000000915C: 7E043AFE DEADBEEF DEADBEEF
	s_wait_loadcnt 0x0                                         // 000000009168: BFC00000
	ds_mskor_rtn_b64 v[2:3], v1, v[4:5], v[6:7]                // 00000000916C: D9B00000 02060401
	s_wait_dscnt 0x0                                           // 000000009174: BFC60000
	s_barrier_signal -1                                        // 000000009178: BE804EC1
	s_barrier_wait 0xffff                                      // 00000000917C: BF94FFFF
	ds_load_b64 v[4:5], v1                                     // 000000009180: D9D80000 04000001
	s_wait_dscnt 0x0                                           // 000000009188: BFC60000
	global_store_b128 v0, v[2:5], s[4:5] scale_offset          // 00000000918C: EE074004 01010000 00000000
	s_endpgm                                                   // 000000009198: BFB00000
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

0000000000009200 <ds_min_rtn_f64>:
	s_clause 0x1                                               // 000000009200: BF850001
	s_load_b128 s[4:7], s[0:1], 0x0                            // 000000009204: F4004100 F8000000
	s_load_b64 s[2:3], s[0:1], 0x10                            // 00000000920C: F4002080 F8000010
	v_lshlrev_b32_e32 v1, 3, v0                                // 000000009214: 30020083
	s_wait_kmcnt 0x0                                           // 000000009218: BFC70000
	global_load_b64 v[2:3], v0, s[6:7] scale_offset            // 00000000921C: EE054006 00010002 00000000
	s_wait_loadcnt 0x0                                         // 000000009228: BFC00000
	ds_store_b64 v1, v[2:3]                                    // 00000000922C: D9340000 00000201
	s_wait_dscnt 0x0                                           // 000000009234: BFC60000
	s_barrier_signal -1                                        // 000000009238: BE804EC1
	s_barrier_wait 0xffff                                      // 00000000923C: BF94FFFF
	s_clause 0x1                                               // 000000009240: BF850001
	global_load_b64 v[4:5], v0, s[2:3] scale_offset            // 000000009244: EE054002 00010004 00000000
	global_load_b64 v[6:7], v0, s[2:3] offset:2048 scale_offset// 000000009250: EE054002 00010006 00080000
	v_mov_b64_e32 v[2:3], lit64(0xdeadbeefdeadbeef)            // 00000000925C: 7E043AFE DEADBEEF DEADBEEF
	s_wait_loadcnt 0x0                                         // 000000009268: BFC00000
	ds_min_num_rtn_f64 v[2:3], v1, v[4:5]                      // 00000000926C: D9C80000 02000401
	s_wait_dscnt 0x0                                           // 000000009274: BFC60000
	s_barrier_signal -1                                        // 000000009278: BE804EC1
	s_barrier_wait 0xffff                                      // 00000000927C: BF94FFFF
	ds_load_b64 v[4:5], v1                                     // 000000009280: D9D80000 04000001
	s_wait_dscnt 0x0                                           // 000000009288: BFC60000
	global_store_b128 v0, v[2:5], s[4:5] scale_offset          // 00000000928C: EE074004 01010000 00000000
	s_endpgm                                                   // 000000009298: BFB00000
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

0000000000009300 <ds_max_f64>:
	s_clause 0x1                                               // 000000009300: BF850001
	s_load_b128 s[4:7], s[0:1], 0x0                            // 000000009304: F4004100 F8000000
	s_load_b64 s[2:3], s[0:1], 0x10                            // 00000000930C: F4002080 F8000010
	v_lshlrev_b32_e32 v1, 3, v0                                // 000000009314: 30020083
	s_wait_kmcnt 0x0                                           // 000000009318: BFC70000
	global_load_b64 v[2:3], v0, s[6:7] scale_offset            // 00000000931C: EE054006 00010002 00000000
	s_wait_loadcnt 0x0                                         // 000000009328: BFC00000
	ds_store_b64 v1, v[2:3]                                    // 00000000932C: D9340000 00000201
	s_wait_dscnt 0x0                                           // 000000009334: BFC60000
	s_barrier_signal -1                                        // 000000009338: BE804EC1
	s_barrier_wait 0xffff                                      // 00000000933C: BF94FFFF
	s_clause 0x1                                               // 000000009340: BF850001
	global_load_b64 v[4:5], v0, s[2:3] scale_offset            // 000000009344: EE054002 00010004 00000000
	global_load_b64 v[6:7], v0, s[2:3] offset:2048 scale_offset// 000000009350: EE054002 00010006 00080000
	v_mov_b64_e32 v[2:3], lit64(0xdeadbeefdeadbeef)            // 00000000935C: 7E043AFE DEADBEEF DEADBEEF
	s_wait_loadcnt 0x0                                         // 000000009368: BFC00000
	ds_max_num_f64 v1, v[4:5]                                  // 00000000936C: D94C0000 00000401
	s_wait_dscnt 0x0                                           // 000000009374: BFC60000
	s_barrier_signal -1                                        // 000000009378: BE804EC1
	s_barrier_wait 0xffff                                      // 00000000937C: BF94FFFF
	ds_load_b64 v[4:5], v1                                     // 000000009380: D9D80000 04000001
	s_wait_dscnt 0x0                                           // 000000009388: BFC60000
	global_store_b128 v0, v[2:5], s[4:5] scale_offset          // 00000000938C: EE074004 01010000 00000000
	s_endpgm                                                   // 000000009398: BFB00000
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

0000000000009400 <ds_condxchg32_rtn_b64>:
	s_clause 0x1                                               // 000000009400: BF850001
	s_load_b128 s[4:7], s[0:1], 0x0                            // 000000009404: F4004100 F8000000
	s_load_b64 s[2:3], s[0:1], 0x10                            // 00000000940C: F4002080 F8000010
	v_lshlrev_b32_e32 v1, 3, v0                                // 000000009414: 30020083
	s_wait_kmcnt 0x0                                           // 000000009418: BFC70000
	global_load_b64 v[2:3], v0, s[6:7] scale_offset            // 00000000941C: EE054006 00010002 00000000
	s_wait_loadcnt 0x0                                         // 000000009428: BFC00000
	ds_store_b64 v1, v[2:3]                                    // 00000000942C: D9340000 00000201
	s_wait_dscnt 0x0                                           // 000000009434: BFC60000
	s_barrier_signal -1                                        // 000000009438: BE804EC1
	s_barrier_wait 0xffff                                      // 00000000943C: BF94FFFF
	s_clause 0x1                                               // 000000009440: BF850001
	global_load_b64 v[4:5], v0, s[2:3] scale_offset            // 000000009444: EE054002 00010004 00000000
	global_load_b64 v[6:7], v0, s[2:3] offset:2048 scale_offset// 000000009450: EE054002 00010006 00080000
	v_mov_b64_e32 v[2:3], lit64(0xdeadbeefdeadbeef)            // 00000000945C: 7E043AFE DEADBEEF DEADBEEF
	s_wait_loadcnt 0x0                                         // 000000009468: BFC00000
	ds_condxchg32_rtn_b64 v[2:3], v1, v[4:5]                   // 00000000946C: D9F80000 02000401
	s_wait_dscnt 0x0                                           // 000000009474: BFC60000
	s_barrier_signal -1                                        // 000000009478: BE804EC1
	s_barrier_wait 0xffff                                      // 00000000947C: BF94FFFF
	ds_load_b64 v[4:5], v1                                     // 000000009480: D9D80000 04000001
	s_wait_dscnt 0x0                                           // 000000009488: BFC60000
	global_store_b128 v0, v[2:5], s[4:5] scale_offset          // 00000000948C: EE074004 01010000 00000000
	s_endpgm                                                   // 000000009498: BFB00000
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

0000000000009500 <ds_cond_sub_rtn_u32>:
	s_clause 0x1                                               // 000000009500: BF850001
	s_load_b128 s[4:7], s[0:1], 0x0                            // 000000009504: F4004100 F8000000
	s_load_b64 s[2:3], s[0:1], 0x10                            // 00000000950C: F4002080 F8000010
	v_dual_mov_b32 v2, 0xdeadbeef :: v_dual_lshlrev_b32 v3, 2, v0// 000000009514: CA2200FF 02020082 DEADBEEF
	s_wait_kmcnt 0x0                                           // 000000009520: BFC70000
	global_load_b32 v1, v0, s[6:7] scale_offset                // 000000009524: EE050006 00010001 00000000
	s_wait_loadcnt 0x0                                         // 000000009530: BFC00000
	ds_store_b32 v3, v1                                        // 000000009534: D8340000 00000103
	s_wait_dscnt 0x0                                           // 00000000953C: BFC60000
	s_barrier_signal -1                                        // 000000009540: BE804EC1
	s_barrier_wait 0xffff                                      // 000000009544: BF94FFFF
	s_clause 0x1                                               // 000000009548: BF850001
	global_load_b32 v1, v0, s[2:3] scale_offset                // 00000000954C: EE050002 00010001 00000000
	global_load_b32 v4, v0, s[2:3] offset:1024 scale_offset    // 000000009558: EE050002 00010004 00040000
	s_wait_loadcnt 0x0                                         // 000000009564: BFC00000
	ds_cond_sub_rtn_u32 v2, v3, v1                             // 000000009568: DAA00000 02000103
	s_wait_dscnt 0x0                                           // 000000009570: BFC60000
	s_barrier_signal -1                                        // 000000009574: BE804EC1
	s_barrier_wait 0xffff                                      // 000000009578: BF94FFFF
	ds_load_b32 v3, v3                                         // 00000000957C: D8D80000 03000003
	s_wait_dscnt 0x0                                           // 000000009584: BFC60000
	global_store_b64 v0, v[2:3], s[4:5] scale_offset           // 000000009588: EE06C004 01010000 00000000
	s_endpgm                                                   // 000000009594: BFB00000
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

0000000000009600 <ds_cond_sub_u32>:
	s_clause 0x1                                               // 000000009600: BF850001
	s_load_b128 s[4:7], s[0:1], 0x0                            // 000000009604: F4004100 F8000000
	s_load_b64 s[2:3], s[0:1], 0x10                            // 00000000960C: F4002080 F8000010
	v_dual_mov_b32 v2, 0xdeadbeef :: v_dual_lshlrev_b32 v3, 2, v0// 000000009614: CA2200FF 02020082 DEADBEEF
	s_wait_kmcnt 0x0                                           // 000000009620: BFC70000
	global_load_b32 v1, v0, s[6:7] scale_offset                // 000000009624: EE050006 00010001 00000000
	s_wait_loadcnt 0x0                                         // 000000009630: BFC00000
	ds_store_b32 v3, v1                                        // 000000009634: D8340000 00000103
	s_wait_dscnt 0x0                                           // 00000000963C: BFC60000
	s_barrier_signal -1                                        // 000000009640: BE804EC1
	s_barrier_wait 0xffff                                      // 000000009644: BF94FFFF
	s_clause 0x1                                               // 000000009648: BF850001
	global_load_b32 v1, v0, s[2:3] scale_offset                // 00000000964C: EE050002 00010001 00000000
	global_load_b32 v4, v0, s[2:3] offset:1024 scale_offset    // 000000009658: EE050002 00010004 00040000
	s_wait_loadcnt 0x0                                         // 000000009664: BFC00000
	ds_cond_sub_u32 v3, v1                                     // 000000009668: DA600000 00000103
	s_wait_dscnt 0x0                                           // 000000009670: BFC60000
	s_barrier_signal -1                                        // 000000009674: BE804EC1
	s_barrier_wait 0xffff                                      // 000000009678: BF94FFFF
	ds_load_b32 v3, v3                                         // 00000000967C: D8D80000 03000003
	s_wait_dscnt 0x0                                           // 000000009684: BFC60000
	global_store_b64 v0, v[2:3], s[4:5] scale_offset           // 000000009688: EE06C004 01010000 00000000
	s_endpgm                                                   // 000000009694: BFB00000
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

0000000000009700 <ds_sub_clamp_rtn_u32>:
	s_clause 0x1                                               // 000000009700: BF850001
	s_load_b128 s[4:7], s[0:1], 0x0                            // 000000009704: F4004100 F8000000
	s_load_b64 s[2:3], s[0:1], 0x10                            // 00000000970C: F4002080 F8000010
	v_dual_mov_b32 v2, 0xdeadbeef :: v_dual_lshlrev_b32 v3, 2, v0// 000000009714: CA2200FF 02020082 DEADBEEF
	s_wait_kmcnt 0x0                                           // 000000009720: BFC70000
	global_load_b32 v1, v0, s[6:7] scale_offset                // 000000009724: EE050006 00010001 00000000
	s_wait_loadcnt 0x0                                         // 000000009730: BFC00000
	ds_store_b32 v3, v1                                        // 000000009734: D8340000 00000103
	s_wait_dscnt 0x0                                           // 00000000973C: BFC60000
	s_barrier_signal -1                                        // 000000009740: BE804EC1
	s_barrier_wait 0xffff                                      // 000000009744: BF94FFFF
	s_clause 0x1                                               // 000000009748: BF850001
	global_load_b32 v1, v0, s[2:3] scale_offset                // 00000000974C: EE050002 00010001 00000000
	global_load_b32 v4, v0, s[2:3] offset:1024 scale_offset    // 000000009758: EE050002 00010004 00040000
	s_wait_loadcnt 0x0                                         // 000000009764: BFC00000
	ds_sub_clamp_rtn_u32 v2, v3, v1                            // 000000009768: DAA40000 02000103
	s_wait_dscnt 0x0                                           // 000000009770: BFC60000
	s_barrier_signal -1                                        // 000000009774: BE804EC1
	s_barrier_wait 0xffff                                      // 000000009778: BF94FFFF
	ds_load_b32 v3, v3                                         // 00000000977C: D8D80000 03000003
	s_wait_dscnt 0x0                                           // 000000009784: BFC60000
	global_store_b64 v0, v[2:3], s[4:5] scale_offset           // 000000009788: EE06C004 01010000 00000000
	s_endpgm                                                   // 000000009794: BFB00000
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

0000000000009800 <ds_exchange2>:
	s_load_b128 s[4:7], s[0:1], 0x0                            // 000000009800: F4004100 F8000000
	v_dual_lshlrev_b32 v5, 2, v0 :: v_dual_lshlrev_b32 v1, 4, v0// 000000009808: CF451082 00000084 01000005
	v_cmp_gt_u32_e32 vcc_lo, 64, v0                            // 000000009814: 7C9800C0
	s_wait_kmcnt 0x0                                           // 000000009818: BFC70000
	s_clause 0x1                                               // 00000000981C: BF850001
	global_load_b32 v3, v0, s[6:7] scale_offset                // 000000009820: EE050006 00010003 00000000
	global_load_b32 v4, v0, s[6:7] offset:1024 scale_offset    // 00000000982C: EE050006 00010004 00040000
	v_lshl_add_u32 v2, v0, 2, v5                               // 000000009838: D6460002 04150500
	s_wait_loadcnt 0x0                                         // 000000009840: BFC00000
	ds_store_2addr_stride64_b32 v5, v3, v4 offset1:4           // 000000009844: D83C0400 00040305
	s_wait_dscnt 0x0                                           // 00000000984C: BFC60000
	s_barrier_signal -1                                        // 000000009850: BE804EC1
	s_barrier_wait 0xffff                                      // 000000009854: BF94FFFF
	s_and_saveexec_b32 s2, vcc_lo                              // 000000009858: BE82206A
	s_cbranch_execz 17                                         // 00000000985C: BFA50011 <ds_exchange2+0xa4>
	s_load_b64 s[0:1], s[0:1], 0x10                            // 000000009860: F4002000 F8000010
	s_wait_kmcnt 0x0                                           // 000000009868: BFC70000
	s_clause 0x1                                               // 00000000986C: BF850001
	global_load_b32 v3, v0, s[0:1] scale_offset                // 000000009870: EE050000 00010003 00000000
	global_load_b32 v4, v0, s[0:1] offset:1024 scale_offset    // 00000000987C: EE050000 00010004 00040000
	s_wait_loadcnt 0x0                                         // 000000009888: BFC00000
	ds_storexchg_2addr_rtn_b32 v[4:5], v2, v3, v4 offset1:1    // 00000000988C: D8B80100 04040302
	s_wait_dscnt 0x0                                           // 000000009894: BFC60000
	global_store_b64 v1, v[4:5], s[4:5]                        // 000000009898: EE06C004 02000000 00000001
	s_wait_xcnt 0x0                                            // 0000000098A4: BFC50000
	s_or_b32 exec_lo, exec_lo, s2                              // 0000000098A8: 8C7E027E
	s_wait_storecnt 0x0                                        // 0000000098AC: BFC10000
	s_barrier_signal -1                                        // 0000000098B0: BE804EC1
	s_barrier_wait 0xffff                                      // 0000000098B4: BF94FFFF
	s_and_saveexec_b32 s0, vcc_lo                              // 0000000098B8: BE80206A
	s_cbranch_execz 6                                          // 0000000098BC: BFA50006 <ds_exchange2+0xd8>
	ds_load_b64 v[2:3], v2                                     // 0000000098C0: D9D80000 02000002
	s_wait_dscnt 0x0                                           // 0000000098C8: BFC60000
	global_store_b64 v1, v[2:3], s[4:5] offset:8               // 0000000098CC: EE06C004 01000000 00000801
	s_endpgm                                                   // 0000000098D8: BFB00000
	s_nop 0                                                    // 0000000098DC: BF800000
	s_nop 0                                                    // 0000000098E0: BF800000
	s_nop 0                                                    // 0000000098E4: BF800000
	s_nop 0                                                    // 0000000098E8: BF800000
	s_nop 0                                                    // 0000000098EC: BF800000
	s_nop 0                                                    // 0000000098F0: BF800000
	s_nop 0                                                    // 0000000098F4: BF800000
	s_nop 0                                                    // 0000000098F8: BF800000
	s_nop 0                                                    // 0000000098FC: BF800000

0000000000009900 <ds_exchange2_st64>:
	s_load_b128 s[4:7], s[0:1], 0x0                            // 000000009900: F4004100 F8000000
	v_dual_lshlrev_b32 v2, 3, v0 :: v_dual_lshlrev_b32 v1, 5, v0// 000000009908: CF451083 00000085 01000002
	v_cmp_gt_u32_e32 vcc_lo, 64, v0                            // 000000009914: 7C9800C0
	s_wait_kmcnt 0x0                                           // 000000009918: BFC70000
	global_load_b64 v[4:5], v0, s[6:7] scale_offset            // 00000000991C: EE054006 00010004 00000000
	s_wait_loadcnt 0x0                                         // 000000009928: BFC00000
	ds_store_b64 v2, v[4:5]                                    // 00000000992C: D9340000 00000402
	s_wait_dscnt 0x0                                           // 000000009934: BFC60000
	s_barrier_signal -1                                        // 000000009938: BE804EC1
	s_barrier_wait 0xffff                                      // 00000000993C: BF94FFFF
	s_and_saveexec_b32 s2, vcc_lo                              // 000000009940: BE82206A
	s_cbranch_execz 20                                         // 000000009944: BFA50014 <ds_exchange2_st64+0x98>
	s_load_b64 s[0:1], s[0:1], 0x10                            // 000000009948: F4002000 F8000010
	v_lshlrev_b32_e32 v0, 1, v0                                // 000000009950: 30000081
	s_delay_alu instid0(VALU_DEP_1)                            // 000000009954: BF870001
	v_lshlrev_b32_e32 v0, 2, v0                                // 000000009958: 30000082
	s_wait_kmcnt 0x0                                           // 00000000995C: BFC70000
	s_clause 0x1                                               // 000000009960: BF850001
	global_load_b64 v[4:5], v0, s[0:1]                         // 000000009964: EE054000 00000004 00000000
	global_load_b64 v[6:7], v0, s[0:1] offset:2048             // 000000009970: EE054000 00000006 00080000
	s_wait_loadcnt 0x0                                         // 00000000997C: BFC00000
	ds_storexchg_2addr_stride64_rtn_b64 v[4:7], v2, v[4:5], v[6:7] offset1:1// 000000009980: D9BC0100 04060402
	s_wait_dscnt 0x0                                           // 000000009988: BFC60000
	global_store_b128 v1, v[4:7], s[4:5]                       // 00000000998C: EE074004 02000000 00000001
	s_wait_xcnt 0x0                                            // 000000009998: BFC50000
	s_or_b32 exec_lo, exec_lo, s2                              // 00000000999C: 8C7E027E
	s_wait_storecnt 0x0                                        // 0000000099A0: BFC10000
	s_barrier_signal -1                                        // 0000000099A4: BE804EC1
	s_barrier_wait 0xffff                                      // 0000000099A8: BF94FFFF
	s_and_saveexec_b32 s0, vcc_lo                              // 0000000099AC: BE80206A
	s_cbranch_execz 6                                          // 0000000099B0: BFA50006 <ds_exchange2_st64+0xcc>
	ds_load_2addr_stride64_b64 v[2:5], v2 offset1:1            // 0000000099B4: D9E00100 02000002
	s_wait_dscnt 0x0                                           // 0000000099BC: BFC60000
	global_store_b128 v1, v[2:5], s[4:5] offset:16             // 0000000099C0: EE074004 01000000 00001001
	s_endpgm                                                   // 0000000099CC: BFB00000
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

0000000000009a00 <ds_contention>:
	v_cmp_eq_u32_e32 vcc_lo, 0, v0                             // 000000009A00: 7C940080
	s_and_saveexec_b32 s2, vcc_lo                              // 000000009A04: BE82206A
	s_cbranch_execz 8                                          // 000000009A08: BFA50008 <ds_contention+0x2c>
	v_mov_b64_e32 v[2:3], 0                                    // 000000009A0C: 7E043A80
	v_dual_mov_b32 v1, 0 :: v_dual_mov_b32 v4, 0xff800000      // 000000009A10: CA100080 010400FF FF800000
	ds_store_b64 v1, v[2:3]                                    // 000000009A1C: D9340000 00000201
	ds_store_b32 v1, v4 offset:8                               // 000000009A24: D8340008 00000401
	s_or_b32 exec_lo, exec_lo, s2                              // 000000009A2C: 8C7E027E
	s_clause 0x1                                               // 000000009A30: BF850001
	s_load_b128 s[4:7], s[0:1], 0x0                            // 000000009A34: F4004100 F8000000
	s_load_b64 s[2:3], s[0:1], 0x10                            // 000000009A3C: F4002080 F8000010
	s_wait_dscnt 0x0                                           // 000000009A44: BFC60000
	s_barrier_signal -1                                        // 000000009A48: BE804EC1
	s_barrier_wait 0xffff                                      // 000000009A4C: BF94FFFF
	v_dual_mov_b32 v3, 0 :: v_dual_mov_b32 v6, 8               // 000000009A50: CA100080 03060088
	s_wait_kmcnt 0x0                                           // 000000009A58: BFC70000
	global_load_b32 v1, v0, s[6:7] scale_offset                // 000000009A5C: EE050006 00010001 00000000
	s_load_b32 s0, s[2:3], 0x0                                 // 000000009A68: F4000001 F8000000
	s_wait_kmcnt 0x0                                           // 000000009A70: BFC70000
	v_mov_b32_e32 v2, s0                                       // 000000009A74: 7E040200
	s_wait_loadcnt 0x0                                         // 000000009A78: BFC00000
	ds_inc_rtn_u64 v[4:5], v3, v[2:3]                          // 000000009A7C: D98C0000 04000203
	ds_max_num_rtn_f32 v7, v6, v1                              // 000000009A84: D8CC0000 07000106
	s_wait_dscnt 0x0                                           // 000000009A8C: BFC60000
	s_clause 0x1                                               // 000000009A90: BF850001
	global_store_b32 v0, v4, s[4:5] scale_offset               // 000000009A94: EE068004 02010000 00000000
	global_store_b32 v0, v7, s[4:5] offset:1024 scale_offset   // 000000009AA0: EE068004 03810000 00040000
	s_wait_storecnt 0x0                                        // 000000009AAC: BFC10000
	s_barrier_signal -1                                        // 000000009AB0: BE804EC1
	s_barrier_wait 0xffff                                      // 000000009AB4: BF94FFFF
	s_wait_xcnt 0x0                                            // 000000009AB8: BFC50000
	s_and_saveexec_b32 s0, vcc_lo                              // 000000009ABC: BE80206A
	s_cbranch_execz 8                                          // 000000009AC0: BFA50008 <ds_contention+0xe4>
	ds_load_b64 v[0:1], v3                                     // 000000009AC4: D9D80000 00000003
	ds_load_b32 v2, v3 offset:8                                // 000000009ACC: D8D80008 02000003
	s_wait_dscnt 0x0                                           // 000000009AD4: BFC60000
	global_store_b96 v3, v[0:2], s[4:5] offset:2048            // 000000009AD8: EE070004 00000000 00080003
	s_endpgm                                                   // 000000009AE4: BFB00000
	s_nop 0                                                    // 000000009AE8: BF800000
	s_nop 0                                                    // 000000009AEC: BF800000
	s_nop 0                                                    // 000000009AF0: BF800000
	s_nop 0                                                    // 000000009AF4: BF800000
	s_nop 0                                                    // 000000009AF8: BF800000
	s_nop 0                                                    // 000000009AFC: BF800000

0000000000009b00 <permutes>:
	s_load_b32 s4, s[0:1], 0x2c                                // 000000009B00: F4000100 F800002C
	s_bfe_u32 s2, ttmp6, 0x4000c                               // 000000009B08: 9302FF72 0004000C
	s_and_b32 s5, ttmp6, 15                                    // 000000009B10: 8B058F72
	s_add_co_i32 s6, s2, 1                                     // 000000009B14: 81068102
	s_getreg_b32 s7, hwreg(HW_REG_IB_STS2, 6, 4)               // 000000009B18: B887199C
	s_mul_i32 s6, ttmp9, s6                                    // 000000009B1C: 96060675
	s_load_b64 s[2:3], s[0:1], 0x10                            // 000000009B20: F4002080 F8000010
	s_add_co_i32 s5, s5, s6                                    // 000000009B28: 81050605
	v_mov_b32_e32 v4, 0x5555                                   // 000000009B2C: 7E0802FF 00005555
	s_wait_kmcnt 0x0                                           // 000000009B34: BFC70000
	s_and_b32 s4, s4, 0xffff                                   // 000000009B38: 8B04FF04 0000FFFF
	s_cmp_eq_u32 s7, 0                                         // 000000009B40: BF068007
	s_cselect_b32 s5, ttmp9, s5                                // 000000009B44: 98050575
	s_delay_alu instid0(SALU_CYCLE_1)                          // 000000009B48: BF870009
	v_mad_u32 v2, s5, s4, v0                                   // 000000009B4C: D6350002 04000805
	s_load_b128 s[4:7], s[0:1], 0x0                            // 000000009B54: F4004100 F8000000
	global_load_b32 v6, v2, s[2:3] scale_offset                // 000000009B5C: EE050002 00010006 00000002
	s_wait_loadcnt 0x0                                         // 000000009B68: BFC00000
	v_ashrrev_i32_e32 v3, 31, v2                               // 000000009B6C: 3406049F
	s_wait_kmcnt 0x0                                           // 000000009B70: BFC70000
	global_load_b32 v1, v2, s[6:7] scale_offset                // 000000009B74: EE050006 00010001 00000002
	s_wait_loadcnt 0x0                                         // 000000009B80: BFC00000
	v_and_b32_e32 v5, 1, v1                                    // 000000009B84: 360A0281
	v_mov_b32_e32 v1, 0x5555                                   // 000000009B88: 7E0202FF 00005555
	s_delay_alu instid0(VALU_DEP_2)                            // 000000009B90: BF870002
	v_cmp_eq_u32_e32 vcc_lo, 1, v5                             // 000000009B94: 7C940A81
	v_mov_b32_e32 v5, 0x5555                                   // 000000009B98: 7E0A02FF 00005555
	s_and_saveexec_b32 s2, vcc_lo                              // 000000009BA0: BE82206A
	s_cbranch_execz 15                                         // 000000009BA4: BFA5000F <permutes+0xe4>
	v_mad_u32_u24 v1, v0, 20, 12                               // 000000009BA8: D60B0001 02312900
	v_mad_u32_u24 v0, v0, 28, 4                                // 000000009BB0: D60B0000 02113900
	s_delay_alu instid0(VALU_DEP_2) | instskip(NEXT) | instid1(VALU_DEP_2)// 000000009BB8: BF870112
	v_and_b32_e32 v1, 0x7c, v1                                 // 000000009BBC: 360202FF 0000007C
	v_and_b32_e32 v0, 0x7c, v0                                 // 000000009BC4: 360000FF 0000007C
	ds_permute_b32 v1, v1, v6                                  // 000000009BCC: DAC80000 01000601
	ds_bpermute_b32 v4, v0, v6                                 // 000000009BD4: DACC0000 04000600
	ds_bpermute_fi_b32 v5, v0, v6                              // 000000009BDC: DB340000 05000600
	s_or_b32 exec_lo, exec_lo, s2                              // 000000009BE4: 8C7E027E
	s_load_b32 s0, s[0:1], 0x18                                // 000000009BE8: F4000000 F8000018
	v_lshl_add_u64 v[6:7], v[2:3], 2, s[4:5]                   // 000000009BF0: D6520006 00110502
	s_wait_kmcnt 0x0                                           // 000000009BF8: BFC70000
	s_ashr_i32 s1, s0, 31                                      // 000000009BFC: 86019F00
	v_add3_u32 v0, s0, s0, v2                                  // 000000009C00: D6550000 04080000
	s_delay_alu instid0(VALU_DEP_2)                            // 000000009C08: BF870002
	v_lshl_add_u64 v[8:9], s[0:1], 2, v[6:7]                   // 000000009C0C: D6520008 04190400
	s_wait_dscnt 0x2                                           // 000000009C14: BFC60002
	global_store_b32 v[6:7], v1, off                           // 000000009C18: EE06807C 00800000 00000006
	s_wait_dscnt 0x1                                           // 000000009C24: BFC60001
	global_store_b32 v[8:9], v4, off                           // 000000009C28: EE06807C 02000000 00000008
	s_wait_dscnt 0x0                                           // 000000009C34: BFC60000
	global_store_b32 v0, v5, s[4:5] scale_offset               // 000000009C38: EE068004 02810000 00000000
	s_endpgm                                                   // 000000009C44: BFB00000
	s_nop 0                                                    // 000000009C48: BF800000
	s_nop 0                                                    // 000000009C4C: BF800000
	s_nop 0                                                    // 000000009C50: BF800000
	s_nop 0                                                    // 000000009C54: BF800000
	s_nop 0                                                    // 000000009C58: BF800000
	s_nop 0                                                    // 000000009C5C: BF800000
	s_nop 0                                                    // 000000009C60: BF800000
	s_nop 0                                                    // 000000009C64: BF800000
	s_nop 0                                                    // 000000009C68: BF800000
	s_nop 0                                                    // 000000009C6C: BF800000
	s_nop 0                                                    // 000000009C70: BF800000
	s_nop 0                                                    // 000000009C74: BF800000
	s_nop 0                                                    // 000000009C78: BF800000
	s_nop 0                                                    // 000000009C7C: BF800000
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

0000000000009d00 <ds_tr6>:
	s_load_b128 s[4:7], s[0:1], 0x0                            // 000000009D00: F4004100 F8000000
	s_mov_b32 s2, exec_lo                                      // 000000009D08: BE82007E
	v_cmpx_gt_u32_e32 0x300, v0                                // 000000009D0C: 7D9800FF 00000300
	s_cbranch_execz 199                                        // 000000009D14: BFA500C7 <ds_tr6+0x334>
	s_wait_xcnt 0x0                                            // 000000009D18: BFC50000
	s_load_b32 s0, s[0:1], 0x2c                                // 000000009D1C: F4000000 F800002C
	v_cmp_ne_u32_e32 vcc_lo, 0x2ff, v0                         // 000000009D24: 7C9A00FF 000002FF
	v_mov_b32_e32 v1, v0                                       // 000000009D2C: 7E020300
	s_wait_xcnt 0x0                                            // 000000009D30: BFC50000
	s_mov_b32 s1, -1                                           // 000000009D34: BE8100C1
	s_wait_kmcnt 0x0                                           // 000000009D38: BFC70000
	s_and_b32 s3, s0, 0xffff                                   // 000000009D3C: 8B03FF00 0000FFFF
	s_delay_alu instid0(SALU_CYCLE_1) | instskip(SKIP_1) | instid1(SALU_CYCLE_1)// 000000009D44: BF8704A9
	s_cmp_eq_u32 s3, 1                                         // 000000009D48: BF068103
	s_cselect_b32 s0, -1, 0                                    // 000000009D4C: 980080C1
	s_and_b32 s8, vcc_lo, s0                                   // 000000009D50: 8B08006A
	s_delay_alu instid0(SALU_CYCLE_1)                          // 000000009D54: BF870009
	s_and_saveexec_b32 s0, s8                                  // 000000009D58: BE802008
	s_cbranch_execz 154                                        // 000000009D5C: BFA5009A <ds_tr6+0x2c8>
	v_sub_nc_u32_e32 v1, 0x2fe, v0                             // 000000009D60: 4C0200FF 000002FE
	s_delay_alu instid0(VALU_DEP_1) | instskip(SKIP_1) | instid1(VALU_DEP_2)// 000000009D68: BF870121
	v_lshrrev_b32_e32 v2, 1, v1                                // 000000009D6C: 32040281
	v_cmp_lt_u32_e32 vcc_lo, 13, v1                            // 000000009D70: 7C92028D
	v_dual_mov_b32 v2, 0 :: v_dual_add_nc_u32 v1, 1, v2        // 000000009D74: CA200080 02000481
	s_and_saveexec_b32 s1, vcc_lo                              // 000000009D7C: BE81206A
	s_cbranch_execz 105                                        // 000000009D80: BFA50069 <ds_tr6+0x228>
	s_delay_alu instid0(VALU_DEP_1)                            // 000000009D84: BF870001
	v_dual_lshlrev_b32 v5, 2, v0 :: v_dual_bitop2_b32 v4, -8, v1 bitop3:0x40// 000000009D88: CF452082 000000C8 04400105
	v_mov_b32_e32 v3, 0                                        // 000000009D94: 7E060280
	s_mov_b32 s8, 0                                            // 000000009D98: BE880080
	s_mov_b32 s9, 0                                            // 000000009D9C: BE890080
	s_delay_alu instid0(VALU_DEP_1) | instid1(SALU_CYCLE_1)    // 000000009DA0: BF870481
	v_dual_mov_b32 v7, v3 :: v_dual_add_nc_u32 v2, s9, v0      // 000000009DA4: CA200103 07020009
	v_dual_mov_b32 v17, v3 :: v_dual_mov_b32 v9, v3            // 000000009DAC: CF208103 00000103 09000011
	s_delay_alu instid0(VALU_DEP_2)                            // 000000009DB8: BF870002
	v_dual_mov_b32 v11, v3 :: v_dual_add_nc_u32 v6, 2, v2      // 000000009DBC: CA200103 0B060482
	v_dual_add_nc_u32 v8, 4, v2 :: v_dual_add_nc_u32 v10, 6, v2// 000000009DC4: CF410084 00020086 0A000208
	v_dual_mov_b32 v13, v3 :: v_dual_mov_b32 v15, v3           // 000000009DD0: CF208103 00000103 0F00000D
	v_dual_add_nc_u32 v12, 8, v2 :: v_dual_add_nc_u32 v14, 10, v2// 000000009DDC: CF410088 0002008A 0E00020C
	v_lshl_add_u64 v[18:19], v[2:3], 2, s[6:7]                 // 000000009DE8: D6520012 00190502
	v_dual_add_nc_u32 v16, 12, v2 :: v_dual_add_nc_u32 v2, 14, v2// 000000009DF0: CF41008C 0002008E 02000210
	v_lshl_add_u64 v[6:7], v[6:7], 2, s[6:7]                   // 000000009DFC: D6520006 00190506
	v_lshl_add_u64 v[8:9], v[8:9], 2, s[6:7]                   // 000000009E04: D6520008 00190508
	v_lshl_add_u64 v[10:11], v[10:11], 2, s[6:7]               // 000000009E0C: D652000A 0019050A
	v_lshl_add_u64 v[12:13], v[12:13], 2, s[6:7]               // 000000009E14: D652000C 0019050C
	v_lshl_add_u64 v[14:15], v[14:15], 2, s[6:7]               // 000000009E1C: D652000E 0019050E
	v_lshl_add_u64 v[16:17], v[16:17], 2, s[6:7]               // 000000009E24: D6520010 00190510
	v_lshl_add_u64 v[20:21], v[2:3], 2, s[6:7]                 // 000000009E2C: D6520014 00190502
	s_clause 0x7                                               // 000000009E34: BF850007
	global_load_b64 v[22:23], v[18:19], off                    // 000000009E38: EE05407C 00000016 00000012
	global_load_b64 v[24:25], v[6:7], off                      // 000000009E44: EE05407C 00000018 00000006
	global_load_b64 v[26:27], v[8:9], off                      // 000000009E50: EE05407C 0000001A 00000008
	global_load_b64 v[28:29], v[10:11], off                    // 000000009E5C: EE05407C 0000001C 0000000A
	global_load_b64 v[30:31], v[12:13], off                    // 000000009E68: EE05407C 0000001E 0000000C
	global_load_b64 v[32:33], v[14:15], off                    // 000000009E74: EE05407C 00000020 0000000E
	global_load_b64 v[34:35], v[16:17], off                    // 000000009E80: EE05407C 00000022 00000010
	global_load_b64 v[36:37], v[20:21], off                    // 000000009E8C: EE05407C 00000024 00000014
	s_add_co_i32 s9, s9, 16                                    // 000000009E98: 81099009
	s_delay_alu instid0(SALU_CYCLE_1)                          // 000000009E9C: BF870009
	v_dual_add_nc_u32 v4, -8, v4 :: v_dual_mov_b32 v2, s9      // 000000009EA0: CF4080C8 00040009 02000004
	s_wait_loadcnt 0x7                                         // 000000009EAC: BFC00007
	ds_store_2addr_b32 v5, v22, v23 offset1:1                  // 000000009EB0: D8380100 00171605
	s_wait_loadcnt 0x6                                         // 000000009EB8: BFC00006
	ds_store_2addr_b32 v5, v24, v25 offset0:2 offset1:3        // 000000009EBC: D8380302 00191805
	s_wait_loadcnt 0x5                                         // 000000009EC4: BFC00005
	ds_store_2addr_b32 v5, v26, v27 offset0:4 offset1:5        // 000000009EC8: D8380504 001B1A05
	s_wait_loadcnt 0x4                                         // 000000009ED0: BFC00004
	ds_store_2addr_b32 v5, v28, v29 offset0:6 offset1:7        // 000000009ED4: D8380706 001D1C05
	s_wait_loadcnt 0x3                                         // 000000009EDC: BFC00003
	ds_store_2addr_b32 v5, v30, v31 offset0:8 offset1:9        // 000000009EE0: D8380908 001F1E05
	s_wait_loadcnt 0x2                                         // 000000009EE8: BFC00002
	ds_store_2addr_b32 v5, v32, v33 offset0:10 offset1:11      // 000000009EEC: D8380B0A 00212005
	s_wait_loadcnt 0x1                                         // 000000009EF4: BFC00001
	ds_store_2addr_b32 v5, v34, v35 offset0:12 offset1:13      // 000000009EF8: D8380D0C 00232205
	s_wait_loadcnt 0x0                                         // 000000009F00: BFC00000
	ds_store_2addr_b32 v5, v36, v37 offset0:14 offset1:15      // 000000009F04: D8380F0E 00252405
	v_cmp_eq_u32_e32 vcc_lo, 0, v4                             // 000000009F0C: 7C940880
	v_add_nc_u32_e32 v5, 64, v5                                // 000000009F10: 4A0A0AC0
	s_or_b32 s8, vcc_lo, s8                                    // 000000009F14: 8C08086A
	s_wait_xcnt 0x0                                            // 000000009F18: BFC50000
	s_and_not1_b32 exec_lo, exec_lo, s8                        // 000000009F1C: 917E087E
	s_cbranch_execnz 65439                                     // 000000009F20: BFA6FF9F <ds_tr6+0xa0>
	s_or_b32 exec_lo, exec_lo, s8                              // 000000009F24: 8C7E087E
	s_delay_alu instid0(SALU_CYCLE_1) | instskip(NEXT) | instid1(VALU_DEP_1)// 000000009F28: BF870099
	s_or_b32 exec_lo, exec_lo, s1                              // 000000009F2C: 8C7E017E
	v_and_b32_e32 v1, 7, v1                                    // 000000009F30: 36020287
	s_mov_b32 s8, 0                                            // 000000009F34: BE880080
	s_mov_b32 s1, exec_lo                                      // 000000009F38: BE81007E
	s_delay_alu instid0(VALU_DEP_1)                            // 000000009F3C: BF870001
	v_cmpx_ne_u32_e32 0, v1                                    // 000000009F40: 7D9A0280
	s_cbranch_execz 23                                         // 000000009F44: BFA50017 <ds_tr6+0x2a4>
	v_dual_add_nc_u32 v2, v0, v2 :: v_dual_lshlrev_b32 v1, 2, v1// 000000009F48: CF411100 00020082 01000102
	s_delay_alu instid0(VALU_DEP_1)                            // 000000009F54: BF870001
	v_dual_mov_b32 v3, 0 :: v_dual_lshlrev_b32 v4, 2, v2       // 000000009F58: CA220080 03040482
	s_delay_alu instid0(VALU_DEP_1) | instskip(NEXT) | instid1(VALU_DEP_3)// 000000009F60: BF870191
	v_lshl_add_u64 v[6:7], v[2:3], 2, s[6:7]                   // 000000009F64: D6520006 00190502
	v_dual_add_nc_u32 v1, -4, v1 :: v_dual_add_nc_u32 v2, 2, v2// 000000009F6C: CF4100C4 00010082 02000201
	global_load_b64 v[6:7], v[6:7], off                        // 000000009F78: EE05407C 00000006 00000006
	v_cmp_eq_u32_e32 vcc_lo, 0, v1                             // 000000009F84: 7C940280
	s_or_b32 s8, vcc_lo, s8                                    // 000000009F88: 8C08086A
	s_wait_loadcnt 0x0                                         // 000000009F8C: BFC00000
	ds_store_2addr_b32 v4, v6, v7 offset1:1                    // 000000009F90: D8380100 00070604
	v_add_nc_u32_e32 v4, 8, v4                                 // 000000009F98: 4A080888
	s_and_not1_b32 exec_lo, exec_lo, s8                        // 000000009F9C: 917E087E
	s_cbranch_execnz 65519                                     // 000000009FA0: BFA6FFEF <ds_tr6+0x260>
	s_or_b32 exec_lo, exec_lo, s1                              // 000000009FA4: 8C7E017E
	v_sub_nc_u32_e32 v1, 0x300, v0                             // 000000009FA8: 4C0200FF 00000300
	s_delay_alu instid0(VALU_DEP_1) | instskip(NEXT) | instid1(VALU_DEP_1)// 000000009FB0: BF870091
	v_and_b32_e32 v2, 0x3fe, v1                                // 000000009FB4: 360402FF 000003FE
	v_cmp_ne_u32_e32 vcc_lo, v1, v2                            // 000000009FBC: 7C9A0501
	v_add_nc_u32_e32 v1, v0, v2                                // 000000009FC0: 4A020500
	s_or_not1_b32 s1, vcc_lo, exec_lo                          // 000000009FC4: 92017E6A
	s_or_b32 exec_lo, exec_lo, s0                              // 000000009FC8: 8C7E007E
	s_delay_alu instid0(SALU_CYCLE_1)                          // 000000009FCC: BF870009
	s_and_b32 exec_lo, exec_lo, s1                             // 000000009FD0: 8B7E017E
	s_cbranch_execz 23                                         // 000000009FD4: BFA50017 <ds_tr6+0x334>
	v_dual_mov_b32 v3, 0 :: v_dual_lshlrev_b32 v2, 2, v1       // 000000009FD8: CA220080 03020282
	s_mov_b32 s1, 0                                            // 000000009FE0: BE810080
	s_lshl_b32 s0, s3, 2                                       // 000000009FE4: 84008203
	s_delay_alu instid0(VALU_DEP_1)                            // 000000009FE8: BF870001
	v_add_nc_u64_e32 v[4:5], s[6:7], v[2:3]                    // 000000009FEC: 50080406
	s_mov_b32 s6, s1                                           // 000000009FF0: BE860001
	global_load_b32 v3, v[4:5], off                            // 000000009FF4: EE05007C 00000003 00000004
	v_add_nc_u32_e32 v1, s3, v1                                // 00000000A000: 4A020203
	s_wait_xcnt 0x0                                            // 00000000A004: BFC50000
	v_add_nc_u64_e32 v[4:5], s[0:1], v[4:5]                    // 00000000A008: 50080800
	s_wait_loadcnt 0x0                                         // 00000000A00C: BFC00000
	ds_store_b32 v2, v3                                        // 00000000A010: D8340000 00000302
	v_add_nc_u32_e32 v2, s0, v2                                // 00000000A018: 4A040400
	v_cmp_lt_u32_e32 vcc_lo, 0x2ff, v1                         // 00000000A01C: 7C9202FF 000002FF
	s_or_b32 s6, vcc_lo, s6                                    // 00000000A024: 8C06066A
	s_delay_alu instid0(SALU_CYCLE_1)                          // 00000000A028: BF870009
	s_and_not1_b32 exec_lo, exec_lo, s6                        // 00000000A02C: 917E067E
	s_cbranch_execnz 65520                                     // 00000000A030: BFA6FFF0 <ds_tr6+0x2f4>
	s_or_b32 exec_lo, exec_lo, s2                              // 00000000A034: 8C7E027E
	v_mul_u32_u24_e32 v1, 5, v0                                // 00000000A038: 16020085
	v_mul_u32_u24_e32 v0, 3, v0                                // 00000000A03C: 16000083
	s_wait_dscnt 0x0                                           // 00000000A040: BFC60000
	s_barrier_signal -1                                        // 00000000A044: BE804EC1
	s_barrier_wait 0xffff                                      // 00000000A048: BF94FFFF
	s_delay_alu instid0(VALU_DEP_1) | instskip(NEXT) | instid1(VALU_DEP_1)// 00000000A04C: BF870091
	v_dual_lshlrev_b32 v3, 2, v0 :: v_dual_bitop2_b32 v1, 31, v1 bitop3:0x40// 00000000A050: CF452082 0000009F 01400103
	v_mul_u32_u24_e32 v1, 12, v1                               // 00000000A05C: 1602028C
	ds_load_tr6_b96 v[0:2], v1                                 // 00000000A060: DBEC0000 00000001
	s_wait_dscnt 0x0                                           // 00000000A068: BFC60000
	s_wait_kmcnt 0x0                                           // 00000000A06C: BFC70000
	global_store_b96 v3, v[0:2], s[4:5]                        // 00000000A070: EE070004 00000000 00000003
	s_endpgm                                                   // 00000000A07C: BFB00000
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

000000000000a100 <ds_tr_formats>:
	s_load_b128 s[4:7], s[0:1], 0x0                            // 00000000A100: F4004100 F8000000
	v_mov_b32_e32 v1, v0                                       // 00000000A108: 7E020300
	s_mov_b32 s2, exec_lo                                      // 00000000A10C: BE82007E
	v_cmpx_gt_u32_e32 0x300, v0                                // 00000000A110: 7D9800FF 00000300
	s_cbranch_execz 198                                        // 00000000A118: BFA500C6 <ds_tr_formats+0x334>
	s_wait_xcnt 0x0                                            // 00000000A11C: BFC50000
	s_load_b32 s0, s[0:1], 0x2c                                // 00000000A120: F4000000 F800002C
	v_cmp_ne_u32_e32 vcc_lo, 0x2ff, v0                         // 00000000A128: 7C9A00FF 000002FF
	s_wait_xcnt 0x0                                            // 00000000A130: BFC50000
	s_mov_b32 s1, -1                                           // 00000000A134: BE8100C1
	s_wait_kmcnt 0x0                                           // 00000000A138: BFC70000
	s_and_b32 s3, s0, 0xffff                                   // 00000000A13C: 8B03FF00 0000FFFF
	s_delay_alu instid0(SALU_CYCLE_1) | instskip(SKIP_1) | instid1(SALU_CYCLE_1)// 00000000A144: BF8704A9
	s_cmp_eq_u32 s3, 1                                         // 00000000A148: BF068103
	s_cselect_b32 s0, -1, 0                                    // 00000000A14C: 980080C1
	s_and_b32 s8, vcc_lo, s0                                   // 00000000A150: 8B08006A
	s_delay_alu instid0(SALU_CYCLE_1)                          // 00000000A154: BF870009
	s_and_saveexec_b32 s0, s8                                  // 00000000A158: BE802008
	s_cbranch_execz 154                                        // 00000000A15C: BFA5009A <ds_tr_formats+0x2c8>
	v_sub_nc_u32_e32 v1, 0x2fe, v0                             // 00000000A160: 4C0200FF 000002FE
	s_delay_alu instid0(VALU_DEP_1) | instskip(SKIP_1) | instid1(VALU_DEP_2)// 00000000A168: BF870121
	v_lshrrev_b32_e32 v2, 1, v1                                // 00000000A16C: 32040281
	v_cmp_lt_u32_e32 vcc_lo, 13, v1                            // 00000000A170: 7C92028D
	v_dual_mov_b32 v2, 0 :: v_dual_add_nc_u32 v1, 1, v2        // 00000000A174: CA200080 02000481
	s_and_saveexec_b32 s1, vcc_lo                              // 00000000A17C: BE81206A
	s_cbranch_execz 105                                        // 00000000A180: BFA50069 <ds_tr_formats+0x228>
	s_delay_alu instid0(VALU_DEP_1)                            // 00000000A184: BF870001
	v_dual_lshlrev_b32 v5, 2, v0 :: v_dual_bitop2_b32 v4, -8, v1 bitop3:0x40// 00000000A188: CF452082 000000C8 04400105
	v_mov_b32_e32 v3, 0                                        // 00000000A194: 7E060280
	s_mov_b32 s8, 0                                            // 00000000A198: BE880080
	s_mov_b32 s9, 0                                            // 00000000A19C: BE890080
	s_delay_alu instid0(VALU_DEP_1) | instid1(SALU_CYCLE_1)    // 00000000A1A0: BF870481
	v_dual_mov_b32 v7, v3 :: v_dual_add_nc_u32 v2, s9, v0      // 00000000A1A4: CA200103 07020009
	v_dual_mov_b32 v17, v3 :: v_dual_mov_b32 v9, v3            // 00000000A1AC: CF208103 00000103 09000011
	s_delay_alu instid0(VALU_DEP_2)                            // 00000000A1B8: BF870002
	v_dual_mov_b32 v11, v3 :: v_dual_add_nc_u32 v6, 2, v2      // 00000000A1BC: CA200103 0B060482
	v_dual_add_nc_u32 v8, 4, v2 :: v_dual_add_nc_u32 v10, 6, v2// 00000000A1C4: CF410084 00020086 0A000208
	v_dual_mov_b32 v13, v3 :: v_dual_mov_b32 v15, v3           // 00000000A1D0: CF208103 00000103 0F00000D
	v_dual_add_nc_u32 v12, 8, v2 :: v_dual_add_nc_u32 v14, 10, v2// 00000000A1DC: CF410088 0002008A 0E00020C
	v_lshl_add_u64 v[18:19], v[2:3], 2, s[6:7]                 // 00000000A1E8: D6520012 00190502
	v_dual_add_nc_u32 v16, 12, v2 :: v_dual_add_nc_u32 v2, 14, v2// 00000000A1F0: CF41008C 0002008E 02000210
	v_lshl_add_u64 v[6:7], v[6:7], 2, s[6:7]                   // 00000000A1FC: D6520006 00190506
	v_lshl_add_u64 v[8:9], v[8:9], 2, s[6:7]                   // 00000000A204: D6520008 00190508
	v_lshl_add_u64 v[10:11], v[10:11], 2, s[6:7]               // 00000000A20C: D652000A 0019050A
	v_lshl_add_u64 v[12:13], v[12:13], 2, s[6:7]               // 00000000A214: D652000C 0019050C
	v_lshl_add_u64 v[14:15], v[14:15], 2, s[6:7]               // 00000000A21C: D652000E 0019050E
	v_lshl_add_u64 v[16:17], v[16:17], 2, s[6:7]               // 00000000A224: D6520010 00190510
	v_lshl_add_u64 v[20:21], v[2:3], 2, s[6:7]                 // 00000000A22C: D6520014 00190502
	s_clause 0x7                                               // 00000000A234: BF850007
	global_load_b64 v[22:23], v[18:19], off                    // 00000000A238: EE05407C 00000016 00000012
	global_load_b64 v[24:25], v[6:7], off                      // 00000000A244: EE05407C 00000018 00000006
	global_load_b64 v[26:27], v[8:9], off                      // 00000000A250: EE05407C 0000001A 00000008
	global_load_b64 v[28:29], v[10:11], off                    // 00000000A25C: EE05407C 0000001C 0000000A
	global_load_b64 v[30:31], v[12:13], off                    // 00000000A268: EE05407C 0000001E 0000000C
	global_load_b64 v[32:33], v[14:15], off                    // 00000000A274: EE05407C 00000020 0000000E
	global_load_b64 v[34:35], v[16:17], off                    // 00000000A280: EE05407C 00000022 00000010
	global_load_b64 v[36:37], v[20:21], off                    // 00000000A28C: EE05407C 00000024 00000014
	s_add_co_i32 s9, s9, 16                                    // 00000000A298: 81099009
	s_delay_alu instid0(SALU_CYCLE_1)                          // 00000000A29C: BF870009
	v_dual_add_nc_u32 v4, -8, v4 :: v_dual_mov_b32 v2, s9      // 00000000A2A0: CF4080C8 00040009 02000004
	s_wait_loadcnt 0x7                                         // 00000000A2AC: BFC00007
	ds_store_2addr_b32 v5, v22, v23 offset1:1                  // 00000000A2B0: D8380100 00171605
	s_wait_loadcnt 0x6                                         // 00000000A2B8: BFC00006
	ds_store_2addr_b32 v5, v24, v25 offset0:2 offset1:3        // 00000000A2BC: D8380302 00191805
	s_wait_loadcnt 0x5                                         // 00000000A2C4: BFC00005
	ds_store_2addr_b32 v5, v26, v27 offset0:4 offset1:5        // 00000000A2C8: D8380504 001B1A05
	s_wait_loadcnt 0x4                                         // 00000000A2D0: BFC00004
	ds_store_2addr_b32 v5, v28, v29 offset0:6 offset1:7        // 00000000A2D4: D8380706 001D1C05
	s_wait_loadcnt 0x3                                         // 00000000A2DC: BFC00003
	ds_store_2addr_b32 v5, v30, v31 offset0:8 offset1:9        // 00000000A2E0: D8380908 001F1E05
	s_wait_loadcnt 0x2                                         // 00000000A2E8: BFC00002
	ds_store_2addr_b32 v5, v32, v33 offset0:10 offset1:11      // 00000000A2EC: D8380B0A 00212005
	s_wait_loadcnt 0x1                                         // 00000000A2F4: BFC00001
	ds_store_2addr_b32 v5, v34, v35 offset0:12 offset1:13      // 00000000A2F8: D8380D0C 00232205
	s_wait_loadcnt 0x0                                         // 00000000A300: BFC00000
	ds_store_2addr_b32 v5, v36, v37 offset0:14 offset1:15      // 00000000A304: D8380F0E 00252405
	v_cmp_eq_u32_e32 vcc_lo, 0, v4                             // 00000000A30C: 7C940880
	v_add_nc_u32_e32 v5, 64, v5                                // 00000000A310: 4A0A0AC0
	s_or_b32 s8, vcc_lo, s8                                    // 00000000A314: 8C08086A
	s_wait_xcnt 0x0                                            // 00000000A318: BFC50000
	s_and_not1_b32 exec_lo, exec_lo, s8                        // 00000000A31C: 917E087E
	s_cbranch_execnz 65439                                     // 00000000A320: BFA6FF9F <ds_tr_formats+0xa0>
	s_or_b32 exec_lo, exec_lo, s8                              // 00000000A324: 8C7E087E
	s_delay_alu instid0(SALU_CYCLE_1) | instskip(NEXT) | instid1(VALU_DEP_1)// 00000000A328: BF870099
	s_or_b32 exec_lo, exec_lo, s1                              // 00000000A32C: 8C7E017E
	v_and_b32_e32 v1, 7, v1                                    // 00000000A330: 36020287
	s_mov_b32 s8, 0                                            // 00000000A334: BE880080
	s_mov_b32 s1, exec_lo                                      // 00000000A338: BE81007E
	s_delay_alu instid0(VALU_DEP_1)                            // 00000000A33C: BF870001
	v_cmpx_ne_u32_e32 0, v1                                    // 00000000A340: 7D9A0280
	s_cbranch_execz 23                                         // 00000000A344: BFA50017 <ds_tr_formats+0x2a4>
	v_dual_add_nc_u32 v2, v0, v2 :: v_dual_lshlrev_b32 v1, 2, v1// 00000000A348: CF411100 00020082 01000102
	s_delay_alu instid0(VALU_DEP_1)                            // 00000000A354: BF870001
	v_dual_mov_b32 v3, 0 :: v_dual_lshlrev_b32 v4, 2, v2       // 00000000A358: CA220080 03040482
	s_delay_alu instid0(VALU_DEP_1) | instskip(NEXT) | instid1(VALU_DEP_3)// 00000000A360: BF870191
	v_lshl_add_u64 v[6:7], v[2:3], 2, s[6:7]                   // 00000000A364: D6520006 00190502
	v_dual_add_nc_u32 v1, -4, v1 :: v_dual_add_nc_u32 v2, 2, v2// 00000000A36C: CF4100C4 00010082 02000201
	global_load_b64 v[6:7], v[6:7], off                        // 00000000A378: EE05407C 00000006 00000006
	v_cmp_eq_u32_e32 vcc_lo, 0, v1                             // 00000000A384: 7C940280
	s_or_b32 s8, vcc_lo, s8                                    // 00000000A388: 8C08086A
	s_wait_loadcnt 0x0                                         // 00000000A38C: BFC00000
	ds_store_2addr_b32 v4, v6, v7 offset1:1                    // 00000000A390: D8380100 00070604
	v_add_nc_u32_e32 v4, 8, v4                                 // 00000000A398: 4A080888
	s_and_not1_b32 exec_lo, exec_lo, s8                        // 00000000A39C: 917E087E
	s_cbranch_execnz 65519                                     // 00000000A3A0: BFA6FFEF <ds_tr_formats+0x260>
	s_or_b32 exec_lo, exec_lo, s1                              // 00000000A3A4: 8C7E017E
	v_sub_nc_u32_e32 v1, 0x300, v0                             // 00000000A3A8: 4C0200FF 00000300
	s_delay_alu instid0(VALU_DEP_1) | instskip(NEXT) | instid1(VALU_DEP_1)// 00000000A3B0: BF870091
	v_and_b32_e32 v2, 0x3fe, v1                                // 00000000A3B4: 360402FF 000003FE
	v_cmp_ne_u32_e32 vcc_lo, v1, v2                            // 00000000A3BC: 7C9A0501
	v_add_nc_u32_e32 v1, v0, v2                                // 00000000A3C0: 4A020500
	s_or_not1_b32 s1, vcc_lo, exec_lo                          // 00000000A3C4: 92017E6A
	s_or_b32 exec_lo, exec_lo, s0                              // 00000000A3C8: 8C7E007E
	s_delay_alu instid0(SALU_CYCLE_1)                          // 00000000A3CC: BF870009
	s_and_b32 exec_lo, exec_lo, s1                             // 00000000A3D0: 8B7E017E
	s_cbranch_execz 23                                         // 00000000A3D4: BFA50017 <ds_tr_formats+0x334>
	v_dual_mov_b32 v3, 0 :: v_dual_lshlrev_b32 v2, 2, v1       // 00000000A3D8: CA220080 03020282
	s_mov_b32 s1, 0                                            // 00000000A3E0: BE810080
	s_lshl_b32 s0, s3, 2                                       // 00000000A3E4: 84008203
	s_delay_alu instid0(VALU_DEP_1)                            // 00000000A3E8: BF870001
	v_add_nc_u64_e32 v[4:5], s[6:7], v[2:3]                    // 00000000A3EC: 50080406
	s_mov_b32 s6, s1                                           // 00000000A3F0: BE860001
	global_load_b32 v3, v[4:5], off                            // 00000000A3F4: EE05007C 00000003 00000004
	v_add_nc_u32_e32 v1, s3, v1                                // 00000000A400: 4A020203
	s_wait_xcnt 0x0                                            // 00000000A404: BFC50000
	v_add_nc_u64_e32 v[4:5], s[0:1], v[4:5]                    // 00000000A408: 50080800
	s_wait_loadcnt 0x0                                         // 00000000A40C: BFC00000
	ds_store_b32 v2, v3                                        // 00000000A410: D8340000 00000302
	v_add_nc_u32_e32 v2, s0, v2                                // 00000000A418: 4A040400
	v_cmp_lt_u32_e32 vcc_lo, 0x2ff, v1                         // 00000000A41C: 7C9202FF 000002FF
	s_or_b32 s6, vcc_lo, s6                                    // 00000000A424: 8C06066A
	s_delay_alu instid0(SALU_CYCLE_1)                          // 00000000A428: BF870009
	s_and_not1_b32 exec_lo, exec_lo, s6                        // 00000000A42C: 917E067E
	s_cbranch_execnz 65520                                     // 00000000A430: BFA6FFF0 <ds_tr_formats+0x2f4>
	s_or_b32 exec_lo, exec_lo, s2                              // 00000000A434: 8C7E027E
	v_mul_u32_u24_e32 v1, 10, v0                               // 00000000A438: 1602008A
	v_mul_u32_u24_e32 v4, 14, v0                               // 00000000A43C: 1608008E
	v_mul_u32_u24_e32 v5, 44, v0                               // 00000000A440: 160A00AC
	v_dual_mov_b32 v3, 0 :: v_dual_lshlrev_b32 v2, 3, v0       // 00000000A444: CA220080 03020083
	s_delay_alu instid0(VALU_DEP_4) | instskip(NEXT) | instid1(VALU_DEP_4)// 00000000A44C: BF870214
	v_and_b32_e32 v1, 62, v1                                   // 00000000A450: 360202BE
	v_and_b32_e32 v6, 62, v4                                   // 00000000A454: 360C08BE
	s_delay_alu instid0(VALU_DEP_4)                            // 00000000A458: BF870004
	v_and_b32_e32 v7, 0x7c, v5                                 // 00000000A45C: 360E0AFF 0000007C
	s_wait_dscnt 0x0                                           // 00000000A464: BFC60000
	s_wait_kmcnt 0x0                                           // 00000000A468: BFC70000
	v_add_nc_u64_e32 v[4:5], s[4:5], v[2:3]                    // 00000000A46C: 50080404
	v_lshlrev_b32_e32 v1, 2, v1                                // 00000000A470: 30020282
	v_lshl_or_b32 v12, v6, 2, 0x100                            // 00000000A474: D656000C 03FD0506 00000100
	v_lshl_or_b32 v13, v7, 2, 0x200                            // 00000000A480: D656000D 03FD0507 00000200
	s_barrier_signal -1                                        // 00000000A48C: BE804EC1
	s_barrier_wait 0xffff                                      // 00000000A490: BF94FFFF
	s_delay_alu instid0(VALU_DEP_4)                            // 00000000A494: BF870004
	v_add_nc_u64_e32 v[6:7], v[4:5], v[2:3]                    // 00000000A498: 500C0504
	ds_load_tr4_b64 v[8:9], v1                                 // 00000000A49C: DBE80000 08000001
	ds_load_tr8_b64 v[10:11], v12                              // 00000000A4A4: DBF40000 0A00000C
	ds_load_tr16_b128 v[2:5], v13                              // 00000000A4AC: DBF00000 0200000D
	s_wait_dscnt 0x0                                           // 00000000A4B4: BFC60000
	s_clause 0x2                                               // 00000000A4B8: BF850002
	global_store_b64 v0, v[8:9], s[4:5] scale_offset           // 00000000A4BC: EE06C004 04010000 00000000
	global_store_b64 v0, v[10:11], s[4:5] offset:256 scale_offset// 00000000A4C8: EE06C004 05010000 00010000
	global_store_b128 v[6:7], v[2:5], off offset:512           // 00000000A4D4: EE07407C 01000000 00020006
	s_endpgm                                                   // 00000000A4E0: BFB00000
	s_nop 0                                                    // 00000000A4E4: BF800000
	s_nop 0                                                    // 00000000A4E8: BF800000
	s_nop 0                                                    // 00000000A4EC: BF800000
	s_nop 0                                                    // 00000000A4F0: BF800000
	s_nop 0                                                    // 00000000A4F4: BF800000
	s_nop 0                                                    // 00000000A4F8: BF800000
	s_nop 0                                                    // 00000000A4FC: BF800000

000000000000a500 <atomic_inc_dec_x2>:
	s_load_b128 s[4:7], s[0:1], 0x0                            // 00000000A500: F4004100 F8000000
	v_dual_mov_b32 v7, 0 :: v_dual_lshlrev_b32 v6, 3, v0       // 00000000A508: CA220080 07060083
	s_wait_xcnt 0x0                                            // 00000000A510: BFC50000
	s_load_b64 s[0:1], s[0:1], 0x10                            // 00000000A514: F4002000 F8000010
	s_wait_kmcnt 0x0                                           // 00000000A51C: BFC70000
	global_load_b32 v1, v6, s[6:7]                             // 00000000A520: EE050006 00000001 00000006
	v_add_nc_u64_e32 v[4:5], s[4:5], v[6:7]                    // 00000000A52C: 50080C04
	s_wait_loadcnt 0x0                                         // 00000000A530: BFC00000
	s_clause 0x1                                               // 00000000A534: BF850001
	global_store_b32 v6, v1, s[4:5]                            // 00000000A538: EE068004 00800000 00000006
	global_load_b32 v1, v6, s[6:7] offset:4                    // 00000000A544: EE050006 00000001 00000406
	s_wait_loadcnt 0x0                                         // 00000000A550: BFC00000
	global_store_b32 v6, v1, s[4:5] offset:4                   // 00000000A554: EE068004 00800000 00000406
	global_load_b64 v[2:3], v0, s[0:1] scale_offset            // 00000000A560: EE054000 00010002 00000000
	s_wait_xcnt 0x0                                            // 00000000A56C: BFC50000
	s_mov_b32 s0, exec_lo                                      // 00000000A570: BE80007E
	v_cmpx_lt_u32_e32 63, v0                                   // 00000000A574: 7D9200BF
	s_xor_b32 s0, exec_lo, s0                                  // 00000000A578: 8D00007E
	s_cbranch_execnz 8                                         // 00000000A57C: BFA60008 <atomic_inc_dec_x2+0xa0>
	s_and_not1_saveexec_b32 s0, s0                             // 00000000A580: BE803000
	s_cbranch_execnz 33                                        // 00000000A584: BFA60021 <atomic_inc_dec_x2+0x10c>
	s_or_b32 exec_lo, exec_lo, s0                              // 00000000A588: 8C7E007E
	s_wait_loadcnt 0x0                                         // 00000000A58C: BFC00000
	global_store_b64 v[4:5], v[2:3], off offset:2048           // 00000000A590: EE06C07C 01000000 00080004
	s_endpgm                                                   // 00000000A59C: BFB00000
	s_mov_b32 s1, exec_lo                                      // 00000000A5A0: BE81007E
	v_cmpx_lt_u32_e32 0x7f, v0                                 // 00000000A5A4: 7D9200FF 0000007F
	s_xor_b32 s1, exec_lo, s1                                  // 00000000A5AC: 8D01017E
	s_cbranch_execz 10                                         // 00000000A5B0: BFA5000A <atomic_inc_dec_x2+0xdc>
	s_and_b32 s5, s5, 0x1ffffff                                // 00000000A5B4: 8B05FF05 01FFFFFF
	s_mov_b32 s7, 0                                            // 00000000A5BC: BE870080
	s_mov_b32 s6, 16                                           // 00000000A5C0: BE860090
	s_wait_loadcnt 0x0                                         // 00000000A5C4: BFC00000
	buffer_atomic_inc_u64 v[2:3], v6, s[4:7], null offen th:TH_ATOMIC_RETURN// 00000000A5C8: C413007C 40900802 00000006
	s_wait_loadcnt 0x0                                         // 00000000A5D4: BFC00000
	s_wait_storecnt 0x0                                        // 00000000A5D8: BFC10000
	s_and_not1_saveexec_b32 s1, s1                             // 00000000A5DC: BE813001
	s_cbranch_execz 7                                          // 00000000A5E0: BFA50007 <atomic_inc_dec_x2+0x100>
	s_wait_loadcnt 0x0                                         // 00000000A5E4: BFC00000
	flat_atomic_dec_u64 v[2:3], v[4:5], v[2:3] th:TH_ATOMIC_RETURN// 00000000A5E8: EC13407C 01100002 00000004
	s_wait_loadcnt 0x0                                         // 00000000A5F4: BFC00000
	s_wait_storecnt 0x0                                        // 00000000A5F8: BFC10000
	s_wait_dscnt 0x0                                           // 00000000A5FC: BFC60000
	s_or_b32 exec_lo, exec_lo, s1                              // 00000000A600: 8C7E017E
	s_and_not1_saveexec_b32 s0, s0                             // 00000000A604: BE803000
	s_cbranch_execz 65503                                      // 00000000A608: BFA5FFDF <atomic_inc_dec_x2+0x88>
	s_wait_loadcnt 0x0                                         // 00000000A60C: BFC00000
	global_atomic_inc_u64 v[2:3], v[4:5], v[2:3], off th:TH_ATOMIC_RETURN// 00000000A610: EE13007C 01100002 00000004
	s_wait_loadcnt 0x0                                         // 00000000A61C: BFC00000
	s_wait_storecnt 0x0                                        // 00000000A620: BFC10000
	s_or_b32 exec_lo, exec_lo, s0                              // 00000000A624: 8C7E007E
	global_store_b64 v[4:5], v[2:3], off offset:2048           // 00000000A628: EE06C07C 01000000 00080004
	s_endpgm                                                   // 00000000A634: BFB00000
	s_nop 0                                                    // 00000000A638: BF800000
	s_nop 0                                                    // 00000000A63C: BF800000
	s_nop 0                                                    // 00000000A640: BF800000
	s_nop 0                                                    // 00000000A644: BF800000
	s_nop 0                                                    // 00000000A648: BF800000
	s_nop 0                                                    // 00000000A64C: BF800000
	s_nop 0                                                    // 00000000A650: BF800000
	s_nop 0                                                    // 00000000A654: BF800000
	s_nop 0                                                    // 00000000A658: BF800000
	s_nop 0                                                    // 00000000A65C: BF800000
	s_nop 0                                                    // 00000000A660: BF800000
	s_nop 0                                                    // 00000000A664: BF800000
	s_nop 0                                                    // 00000000A668: BF800000
	s_nop 0                                                    // 00000000A66C: BF800000
	s_nop 0                                                    // 00000000A670: BF800000
	s_nop 0                                                    // 00000000A674: BF800000
	s_nop 0                                                    // 00000000A678: BF800000
	s_nop 0                                                    // 00000000A67C: BF800000
	s_nop 0                                                    // 00000000A680: BF800000
	s_nop 0                                                    // 00000000A684: BF800000
	s_nop 0                                                    // 00000000A688: BF800000
	s_nop 0                                                    // 00000000A68C: BF800000
	s_nop 0                                                    // 00000000A690: BF800000
	s_nop 0                                                    // 00000000A694: BF800000
	s_nop 0                                                    // 00000000A698: BF800000
	s_nop 0                                                    // 00000000A69C: BF800000
	s_nop 0                                                    // 00000000A6A0: BF800000
	s_nop 0                                                    // 00000000A6A4: BF800000
	s_nop 0                                                    // 00000000A6A8: BF800000
	s_nop 0                                                    // 00000000A6AC: BF800000
	s_nop 0                                                    // 00000000A6B0: BF800000
	s_nop 0                                                    // 00000000A6B4: BF800000
	s_nop 0                                                    // 00000000A6B8: BF800000
	s_nop 0                                                    // 00000000A6BC: BF800000
	s_nop 0                                                    // 00000000A6C0: BF800000
	s_nop 0                                                    // 00000000A6C4: BF800000
	s_nop 0                                                    // 00000000A6C8: BF800000
	s_nop 0                                                    // 00000000A6CC: BF800000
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

000000000000a700 <atomic_inc_x2_contention>:
	s_clause 0x2                                               // 00000000A700: BF850002
	s_load_b64 s[2:3], s[0:1], 0x10                            // 00000000A704: F4002080 F8000010
	s_load_b32 s6, s[0:1], 0x2c                                // 00000000A70C: F4000180 F800002C
	s_load_b64 s[4:5], s[0:1], 0x0                             // 00000000A714: F4002100 F8000000
	s_getreg_b32 s7, hwreg(HW_REG_IB_STS2, 6, 4)               // 00000000A71C: B887199C
	s_wait_kmcnt 0x0                                           // 00000000A720: BFC70000
	s_load_b64 s[0:1], s[2:3], 0x0                             // 00000000A724: F4002001 F8000000
	s_wait_xcnt 0x0                                            // 00000000A72C: BFC50000
	s_bfe_u32 s2, ttmp6, 0x4000c                               // 00000000A730: 9302FF72 0004000C
	s_and_b32 s3, s6, 0xffff                                   // 00000000A738: 8B03FF06 0000FFFF
	s_add_co_i32 s2, s2, 1                                     // 00000000A740: 81028102
	s_and_b32 s6, ttmp6, 15                                    // 00000000A744: 8B068F72
	s_mul_i32 s2, ttmp9, s2                                    // 00000000A748: 96020275
	s_delay_alu instid0(SALU_CYCLE_1) | instskip(SKIP_2) | instid1(SALU_CYCLE_1)// 00000000A74C: BF8704B9
	s_add_co_i32 s6, s6, s2                                    // 00000000A750: 81060206
	s_cmp_eq_u32 s7, 0                                         // 00000000A754: BF068007
	s_cselect_b32 s2, ttmp9, s6                                // 00000000A758: 98020675
	v_mad_u32 v4, s2, s3, v0                                   // 00000000A75C: D6350004 04000602
	v_mov_b64_e32 v[0:1], s[4:5]                               // 00000000A764: 7E003A04
	s_wait_kmcnt 0x0                                           // 00000000A768: BFC70000
	v_mov_b64_e32 v[2:3], s[0:1]                               // 00000000A76C: 7E043A00
	global_atomic_inc_u64 v[0:1], v[0:1], v[2:3], off th:TH_ATOMIC_RETURN// 00000000A770: EE13007C 01100000 00000000
	s_wait_loadcnt 0x0                                         // 00000000A77C: BFC00000
	s_wait_storecnt 0x0                                        // 00000000A780: BFC10000
	global_store_b32 v4, v0, s[4:5] offset:8 scale_offset      // 00000000A784: EE068004 00010000 00000804
	s_endpgm                                                   // 00000000A790: BFB00000
	s_nop 0                                                    // 00000000A794: BF800000
	s_nop 0                                                    // 00000000A798: BF800000
	s_nop 0                                                    // 00000000A79C: BF800000
	s_nop 0                                                    // 00000000A7A0: BF800000
	s_nop 0                                                    // 00000000A7A4: BF800000
	s_nop 0                                                    // 00000000A7A8: BF800000
	s_nop 0                                                    // 00000000A7AC: BF800000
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

000000000000a800 <atomics_gfx12>:
	s_clause 0x1                                               // 00000000A800: BF850001
	s_load_b128 s[4:7], s[0:1], 0x0                            // 00000000A804: F4004100 F8000000
	s_load_b64 s[2:3], s[0:1], 0x10                            // 00000000A80C: F4002080 F8000010
	v_dual_mov_b32 v5, 0 :: v_dual_lshlrev_b32 v4, 2, v0       // 00000000A814: CA220080 05040082
	s_wait_xcnt 0x0                                            // 00000000A81C: BFC50000
	s_mov_b32 s0, exec_lo                                      // 00000000A820: BE80007E
	s_wait_kmcnt 0x0                                           // 00000000A824: BFC70000
	global_load_b32 v1, v0, s[6:7] scale_offset                // 00000000A828: EE050006 00010001 00000000
	v_add_nc_u64_e32 v[2:3], s[4:5], v[4:5]                    // 00000000A834: 50040804
	s_wait_xcnt 0x0                                            // 00000000A838: BFC50000
	s_mov_b32 s7, 0                                            // 00000000A83C: BE870080
	s_mov_b32 s6, 8                                            // 00000000A840: BE860088
	s_wait_loadcnt 0x0                                         // 00000000A844: BFC00000
	s_clause 0x1                                               // 00000000A848: BF850001
	global_store_b32 v0, v1, s[4:5] scale_offset               // 00000000A84C: EE068004 00810000 00000000
	global_load_b32 v1, v0, s[2:3] scale_offset                // 00000000A858: EE050002 00010001 00000000
	s_and_b32 s5, s5, 0x1ffffff                                // 00000000A864: 8B05FF05 01FFFFFF
	s_wait_xcnt 0x0                                            // 00000000A86C: BFC50000
	v_cmpx_lt_u32_e32 63, v0                                   // 00000000A870: 7D9200BF
	s_xor_b32 s0, exec_lo, s0                                  // 00000000A874: 8D00007E
	s_cbranch_execz 126                                        // 00000000A878: BFA5007E <atomics_gfx12+0x274>
	s_mov_b32 s1, exec_lo                                      // 00000000A87C: BE81007E
	v_cmpx_lt_u32_e32 0x7f, v0                                 // 00000000A880: 7D9200FF 0000007F
	s_xor_b32 s1, exec_lo, s1                                  // 00000000A888: 8D01017E
	s_cbranch_execz 58                                         // 00000000A88C: BFA5003A <atomics_gfx12+0x178>
	v_mov_b32_e32 v5, 0                                        // 00000000A890: 7E0A0280
	s_mov_b32 s2, exec_lo                                      // 00000000A894: BE82007E
	v_cmpx_gt_u32_e32 0xc0, v0                                 // 00000000A898: 7D9800FF 000000C0
	s_cbranch_execz 175                                        // 00000000A8A0: BFA500AF <atomics_gfx12+0x360>
	v_and_b32_e32 v0, 3, v0                                    // 00000000A8A4: 36000083
	s_mov_b32 s3, exec_lo                                      // 00000000A8A8: BE83007E
	s_delay_alu instid0(VALU_DEP_1)                            // 00000000A8AC: BF870001
	v_cmpx_lt_i32_e32 1, v0                                    // 00000000A8B0: 7D820081
	s_xor_b32 s3, exec_lo, s3                                  // 00000000A8B4: 8D03037E
	s_cbranch_execz 21                                         // 00000000A8B8: BFA50015 <atomics_gfx12+0x110>
	s_mov_b32 s8, exec_lo                                      // 00000000A8BC: BE88007E
	v_cmpx_lt_i32_e32 2, v0                                    // 00000000A8C0: 7D820082
	s_xor_b32 s8, exec_lo, s8                                  // 00000000A8C4: 8D08087E
	s_cbranch_execz 7                                          // 00000000A8C8: BFA50007 <atomics_gfx12+0xe8>
	s_wait_loadcnt 0x0                                         // 00000000A8CC: BFC00000
	buffer_atomic_max_num_f32 v1, v4, s[4:7], null offen th:TH_ATOMIC_RETURN// 00000000A8D0: C414807C 40900801 00000004
	s_wait_loadcnt 0x0                                         // 00000000A8DC: BFC00000
	s_wait_storecnt 0x0                                        // 00000000A8E0: BFC10000
	v_mov_b32_e32 v5, v1                                       // 00000000A8E4: 7E0A0301
	s_and_not1_saveexec_b32 s8, s8                             // 00000000A8E8: BE883008
	s_cbranch_execz 7                                          // 00000000A8EC: BFA50007 <atomics_gfx12+0x10c>
	s_wait_loadcnt 0x0                                         // 00000000A8F0: BFC00000
	buffer_atomic_min_num_f32 v1, v4, s[4:7], null offen th:TH_ATOMIC_RETURN// 00000000A8F4: C414407C 40900801 00000004
	s_wait_loadcnt 0x0                                         // 00000000A900: BFC00000
	s_wait_storecnt 0x0                                        // 00000000A904: BFC10000
	v_mov_b32_e32 v5, v1                                       // 00000000A908: 7E0A0301
	s_or_b32 exec_lo, exec_lo, s8                              // 00000000A90C: 8C7E087E
	s_and_not1_saveexec_b32 s3, s3                             // 00000000A910: BE833003
	s_cbranch_execz 21                                         // 00000000A914: BFA50015 <atomics_gfx12+0x16c>
	s_mov_b32 s8, exec_lo                                      // 00000000A918: BE88007E
	v_cmpx_ne_u32_e32 1, v0                                    // 00000000A91C: 7D9A0081
	s_xor_b32 s8, exec_lo, s8                                  // 00000000A920: 8D08087E
	s_cbranch_execz 7                                          // 00000000A924: BFA50007 <atomics_gfx12+0x144>
	s_wait_loadcnt 0x0                                         // 00000000A928: BFC00000
	buffer_atomic_cond_sub_u32 v1, v4, s[4:7], null offen th:TH_ATOMIC_RETURN// 00000000A92C: C414007C 40900801 00000004
	s_wait_loadcnt 0x0                                         // 00000000A938: BFC00000
	s_wait_storecnt 0x0                                        // 00000000A93C: BFC10000
	v_mov_b32_e32 v5, v1                                       // 00000000A940: 7E0A0301
	s_and_not1_saveexec_b32 s8, s8                             // 00000000A944: BE883008
	s_cbranch_execz 7                                          // 00000000A948: BFA50007 <atomics_gfx12+0x168>
	s_wait_loadcnt 0x0                                         // 00000000A94C: BFC00000
	buffer_atomic_sub_clamp_u32 v1, v4, s[4:7], null offen th:TH_ATOMIC_RETURN// 00000000A950: C40DC07C 40900801 00000004
	s_wait_loadcnt 0x0                                         // 00000000A95C: BFC00000
	s_wait_storecnt 0x0                                        // 00000000A960: BFC10000
	v_mov_b32_e32 v5, v1                                       // 00000000A964: 7E0A0301
	s_or_b32 exec_lo, exec_lo, s8                              // 00000000A968: 8C7E087E
	s_delay_alu instid0(SALU_CYCLE_1) | instskip(NEXT) | instid1(SALU_CYCLE_1)// 00000000A96C: BF870499
	s_or_b32 exec_lo, exec_lo, s3                              // 00000000A970: 8C7E037E
	s_or_b32 exec_lo, exec_lo, s2                              // 00000000A974: 8C7E027E
	s_and_not1_saveexec_b32 s1, s1                             // 00000000A978: BE813001
	s_cbranch_execz 52                                         // 00000000A97C: BFA50034 <atomics_gfx12+0x250>
	v_and_b32_e32 v0, 3, v0                                    // 00000000A980: 36000083
	s_mov_b32 s2, exec_lo                                      // 00000000A984: BE82007E
	s_delay_alu instid0(VALU_DEP_1)                            // 00000000A988: BF870001
	v_cmpx_lt_i32_e32 1, v0                                    // 00000000A98C: 7D820081
	s_xor_b32 s2, exec_lo, s2                                  // 00000000A990: 8D02027E
	s_cbranch_execz 21                                         // 00000000A994: BFA50015 <atomics_gfx12+0x1ec>
	s_mov_b32 s3, exec_lo                                      // 00000000A998: BE83007E
	v_cmpx_lt_i32_e32 2, v0                                    // 00000000A99C: 7D820082
	s_xor_b32 s3, exec_lo, s3                                  // 00000000A9A0: 8D03037E
	s_cbranch_execz 7                                          // 00000000A9A4: BFA50007 <atomics_gfx12+0x1c4>
	v_mov_b32_e32 v5, 0                                        // 00000000A9A8: 7E0A0280
	s_wait_loadcnt 0x0                                         // 00000000A9AC: BFC00000
	flat_atomic_max_num_f32 v5, v[2:3], v1 th:TH_ATOMIC_RETURN // 00000000A9B0: EC14807C 00900005 00000002
	s_wait_loadcnt 0x0                                         // 00000000A9BC: BFC00000
	s_wait_storecnt 0x0                                        // 00000000A9C0: BFC10000
	s_and_not1_saveexec_b32 s3, s3                             // 00000000A9C4: BE833003
	s_cbranch_execz 7                                          // 00000000A9C8: BFA50007 <atomics_gfx12+0x1e8>
	v_mov_b32_e32 v5, 0                                        // 00000000A9CC: 7E0A0280
	s_wait_loadcnt 0x0                                         // 00000000A9D0: BFC00000
	flat_atomic_min_num_f32 v5, v[2:3], v1 th:TH_ATOMIC_RETURN // 00000000A9D4: EC14407C 00900005 00000002
	s_wait_loadcnt 0x0                                         // 00000000A9E0: BFC00000
	s_wait_storecnt 0x0                                        // 00000000A9E4: BFC10000
	s_or_b32 exec_lo, exec_lo, s3                              // 00000000A9E8: 8C7E037E
	s_and_not1_saveexec_b32 s2, s2                             // 00000000A9EC: BE823002
	s_cbranch_execz 21                                         // 00000000A9F0: BFA50015 <atomics_gfx12+0x248>
	s_mov_b32 s3, exec_lo                                      // 00000000A9F4: BE83007E
	v_cmpx_ne_u32_e32 1, v0                                    // 00000000A9F8: 7D9A0081
	s_xor_b32 s3, exec_lo, s3                                  // 00000000A9FC: 8D03037E
	s_cbranch_execz 7                                          // 00000000AA00: BFA50007 <atomics_gfx12+0x220>
	v_mov_b32_e32 v5, 0                                        // 00000000AA04: 7E0A0280
	s_wait_loadcnt 0x0                                         // 00000000AA08: BFC00000
	flat_atomic_cond_sub_u32 v5, v[2:3], v1 th:TH_ATOMIC_RETURN// 00000000AA0C: EC14007C 00900005 00000002
	s_wait_loadcnt 0x0                                         // 00000000AA18: BFC00000
	s_wait_storecnt 0x0                                        // 00000000AA1C: BFC10000
	s_and_not1_saveexec_b32 s3, s3                             // 00000000AA20: BE833003
	s_cbranch_execz 7                                          // 00000000AA24: BFA50007 <atomics_gfx12+0x244>
	v_mov_b32_e32 v5, 0                                        // 00000000AA28: 7E0A0280
	s_wait_loadcnt 0x0                                         // 00000000AA2C: BFC00000
	flat_atomic_sub_clamp_u32 v5, v[2:3], v1 th:TH_ATOMIC_RETURN// 00000000AA30: EC0DC07C 00900005 00000002
	s_wait_loadcnt 0x0                                         // 00000000AA3C: BFC00000
	s_wait_storecnt 0x0                                        // 00000000AA40: BFC10000
	s_or_b32 exec_lo, exec_lo, s3                              // 00000000AA44: 8C7E037E
	s_delay_alu instid0(SALU_CYCLE_1)                          // 00000000AA48: BF870009
	s_or_b32 exec_lo, exec_lo, s2                              // 00000000AA4C: 8C7E027E
	s_delay_alu instid0(SALU_CYCLE_1)                          // 00000000AA50: BF870009
	s_or_b32 exec_lo, exec_lo, s1                              // 00000000AA54: 8C7E017E
	s_and_not1_saveexec_b32 s0, s0                             // 00000000AA58: BE803000
	s_cbranch_execnz 7                                         // 00000000AA5C: BFA60007 <atomics_gfx12+0x27c>
	s_or_b32 exec_lo, exec_lo, s0                              // 00000000AA60: 8C7E007E
	global_store_b32 v[2:3], v5, off offset:1024               // 00000000AA64: EE06807C 02800000 00040002
	s_endpgm                                                   // 00000000AA70: BFB00000
	s_and_not1_saveexec_b32 s0, s0                             // 00000000AA74: BE803000
	s_cbranch_execz 65529                                      // 00000000AA78: BFA5FFF9 <atomics_gfx12+0x260>
	v_and_b32_e32 v0, 3, v0                                    // 00000000AA7C: 36000083
	s_mov_b32 s1, exec_lo                                      // 00000000AA80: BE81007E
	s_delay_alu instid0(VALU_DEP_1)                            // 00000000AA84: BF870001
	v_cmpx_lt_i32_e32 1, v0                                    // 00000000AA88: 7D820081
	s_xor_b32 s1, exec_lo, s1                                  // 00000000AA8C: 8D01017E
	s_cbranch_execz 21                                         // 00000000AA90: BFA50015 <atomics_gfx12+0x2e8>
	s_mov_b32 s2, exec_lo                                      // 00000000AA94: BE82007E
	v_cmpx_lt_i32_e32 2, v0                                    // 00000000AA98: 7D820082
	s_xor_b32 s2, exec_lo, s2                                  // 00000000AA9C: 8D02027E
	s_cbranch_execz 7                                          // 00000000AAA0: BFA50007 <atomics_gfx12+0x2c0>
	v_mov_b32_e32 v5, 0                                        // 00000000AAA4: 7E0A0280
	s_wait_loadcnt 0x0                                         // 00000000AAA8: BFC00000
	global_atomic_max_num_f32 v5, v[2:3], v1, off th:TH_ATOMIC_RETURN// 00000000AAAC: EE14807C 00900005 00000002
	s_wait_loadcnt 0x0                                         // 00000000AAB8: BFC00000
	s_wait_storecnt 0x0                                        // 00000000AABC: BFC10000
	s_and_not1_saveexec_b32 s2, s2                             // 00000000AAC0: BE823002
	s_cbranch_execz 7                                          // 00000000AAC4: BFA50007 <atomics_gfx12+0x2e4>
	v_mov_b32_e32 v5, 0                                        // 00000000AAC8: 7E0A0280
	s_wait_loadcnt 0x0                                         // 00000000AACC: BFC00000
	global_atomic_min_num_f32 v5, v[2:3], v1, off th:TH_ATOMIC_RETURN// 00000000AAD0: EE14407C 00900005 00000002
	s_wait_loadcnt 0x0                                         // 00000000AADC: BFC00000
	s_wait_storecnt 0x0                                        // 00000000AAE0: BFC10000
	s_or_b32 exec_lo, exec_lo, s2                              // 00000000AAE4: 8C7E027E
	s_and_not1_saveexec_b32 s1, s1                             // 00000000AAE8: BE813001
	s_cbranch_execz 21                                         // 00000000AAEC: BFA50015 <atomics_gfx12+0x344>
	s_mov_b32 s2, exec_lo                                      // 00000000AAF0: BE82007E
	v_cmpx_ne_u32_e32 1, v0                                    // 00000000AAF4: 7D9A0081
	s_xor_b32 s2, exec_lo, s2                                  // 00000000AAF8: 8D02027E
	s_cbranch_execz 7                                          // 00000000AAFC: BFA50007 <atomics_gfx12+0x31c>
	v_mov_b32_e32 v5, 0                                        // 00000000AB00: 7E0A0280
	s_wait_loadcnt 0x0                                         // 00000000AB04: BFC00000
	global_atomic_cond_sub_u32 v5, v[2:3], v1, off th:TH_ATOMIC_RETURN// 00000000AB08: EE14007C 00900005 00000002
	s_wait_loadcnt 0x0                                         // 00000000AB14: BFC00000
	s_wait_storecnt 0x0                                        // 00000000AB18: BFC10000
	s_and_not1_saveexec_b32 s2, s2                             // 00000000AB1C: BE823002
	s_cbranch_execz 7                                          // 00000000AB20: BFA50007 <atomics_gfx12+0x340>
	v_mov_b32_e32 v5, 0                                        // 00000000AB24: 7E0A0280
	s_wait_loadcnt 0x0                                         // 00000000AB28: BFC00000
	global_atomic_sub_clamp_u32 v5, v[2:3], v1, off th:TH_ATOMIC_RETURN// 00000000AB2C: EE0DC07C 00900005 00000002
	s_wait_loadcnt 0x0                                         // 00000000AB38: BFC00000
	s_wait_storecnt 0x0                                        // 00000000AB3C: BFC10000
	s_or_b32 exec_lo, exec_lo, s2                              // 00000000AB40: 8C7E027E
	s_delay_alu instid0(SALU_CYCLE_1) | instskip(NEXT) | instid1(SALU_CYCLE_1)// 00000000AB44: BF870499
	s_or_b32 exec_lo, exec_lo, s1                              // 00000000AB48: 8C7E017E
	s_or_b32 exec_lo, exec_lo, s0                              // 00000000AB4C: 8C7E007E
	global_store_b32 v[2:3], v5, off offset:1024               // 00000000AB50: EE06807C 02800000 00040002
	s_endpgm                                                   // 00000000AB5C: BFB00000
	s_or_b32 exec_lo, exec_lo, s2                              // 00000000AB60: 8C7E027E
	s_and_not1_saveexec_b32 s1, s1                             // 00000000AB64: BE813001
	s_cbranch_execnz 65413                                     // 00000000AB68: BFA6FF85 <atomics_gfx12+0x180>
	s_branch 65464                                             // 00000000AB6C: BFA0FFB8 <atomics_gfx12+0x250>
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

000000000000ac00 <lds_barriers>:
	v_cmp_eq_u32_e32 vcc_lo, 0, v0                             // 00000000AC00: 7C940080
	s_mov_b32 s3, 0                                            // 00000000AC04: BE830080
	s_and_saveexec_b32 s4, vcc_lo                              // 00000000AC08: BE84206A
	s_cbranch_execz 18                                         // 00000000AC0C: BFA50012 <lds_barriers+0x58>
	s_load_b64 s[6:7], s[0:1], 0x10                            // 00000000AC10: F4002180 F8000010
	v_mov_b32_e32 v1, 0                                        // 00000000AC18: 7E020280
	s_wait_kmcnt 0x0                                           // 00000000AC1C: BFC70000
	s_load_b32 s2, s[6:7], 0x0                                 // 00000000AC20: F4000083 F8000000
	s_wait_kmcnt 0x0                                           // 00000000AC28: BFC70000
	s_add_co_i32 s2, s2, -1                                    // 00000000AC2C: 8102C102
	s_delay_alu instid0(SALU_CYCLE_1) | instskip(NEXT) | instid1(SALU_CYCLE_1)// 00000000AC30: BF870499
	s_mul_u64 s[2:3], s[2:3], lit64(0x100000001)               // 00000000AC34: AA82FE02 00000001 00000001
	v_dual_mov_b32 v2, s2 :: v_dual_mov_b32 v3, s3             // 00000000AC40: CA100002 02020003
	v_dual_mov_b32 v4, s2 :: v_dual_mov_b32 v5, s3             // 00000000AC48: CA100002 04040003
	ds_store_b128 v1, v[2:5]                                   // 00000000AC50: DB7C0000 00000201
	s_or_b32 exec_lo, exec_lo, s4                              // 00000000AC58: 8C7E047E
	s_load_b64 s[0:1], s[0:1], 0x0                             // 00000000AC5C: F4002000 F8000000
	v_dual_mov_b32 v1, 0 :: v_dual_mov_b32 v4, 8               // 00000000AC64: CA100080 01040088
	v_mov_b64_e32 v[2:3], 1                                    // 00000000AC6C: 7E043A81
	s_wait_dscnt 0x0                                           // 00000000AC70: BFC60000
	s_barrier_signal -1                                        // 00000000AC74: BE804EC1
	s_barrier_wait 0xffff                                      // 00000000AC78: BF94FFFF
	ds_atomic_barrier_arrive_rtn_b64 v[2:3], v1, v[2:3]        // 00000000AC7C: D9D40000 02000201
	ds_atomic_async_barrier_arrive_b64 v4                      // 00000000AC84: D9580000 00000004
	s_wait_dscnt 0x0                                           // 00000000AC8C: BFC60000
	s_wait_kmcnt 0x0                                           // 00000000AC90: BFC70000
	global_store_b64 v0, v[2:3], s[0:1] scale_offset           // 00000000AC94: EE06C000 01010000 00000000
	s_wait_storecnt 0x0                                        // 00000000ACA0: BFC10000
	s_barrier_signal -1                                        // 00000000ACA4: BE804EC1
	s_barrier_wait 0xffff                                      // 00000000ACA8: BF94FFFF
	s_wait_xcnt 0x0                                            // 00000000ACAC: BFC50000
	s_and_saveexec_b32 s2, vcc_lo                              // 00000000ACB0: BE82206A
	s_cbranch_execz 6                                          // 00000000ACB4: BFA50006 <lds_barriers+0xd0>
	ds_load_b128 v[2:5], v1                                    // 00000000ACB8: DBFC0000 02000001
	s_wait_dscnt 0x0                                           // 00000000ACC0: BFC60000
	global_store_b128 v1, v[2:5], s[0:1] offset:2048           // 00000000ACC4: EE074000 01000000 00080001
	s_endpgm                                                   // 00000000ACD0: BFB00000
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

000000000000ad00 <global_tr>:
	s_load_b128 s[0:3], s[0:1], 0x0                            // 00000000AD00: F4004000 F8000000
	v_mul_u32_u24_e32 v1, 5, v0                                // 00000000AD08: 16020085
	s_delay_alu instid0(VALU_DEP_1) | instskip(NEXT) | instid1(VALU_DEP_1)// 00000000AD0C: BF870091
	v_dual_mov_b32 v3, 0 :: v_dual_bitop2_b32 v1, 31, v1 bitop3:0x40// 00000000AD10: CF212080 0000009F 01400103
	v_lshlrev_b32_e32 v2, 3, v1                                // 00000000AD1C: 30040283
	s_wait_kmcnt 0x0                                           // 00000000AD20: BFC70000
	s_delay_alu instid0(VALU_DEP_1) | instskip(SKIP_1) | instid1(VALU_DEP_1)// 00000000AD24: BF8700A1
	v_add_nc_u64_e32 v[10:11], s[2:3], v[2:3]                  // 00000000AD28: 50140402
	v_mul_u32_u24_e32 v2, 12, v1                               // 00000000AD2C: 1604028C
	v_add_nc_u64_e32 v[12:13], s[2:3], v[2:3]                  // 00000000AD30: 50180402
	v_lshlrev_b32_e32 v2, 4, v1                                // 00000000AD34: 30040284
	v_mul_u32_u24_e32 v1, 3, v0                                // 00000000AD38: 16020083
	s_delay_alu instid0(VALU_DEP_2) | instskip(NEXT) | instid1(VALU_DEP_2)// 00000000AD3C: BF870112
	v_add_nc_u64_e32 v[14:15], s[2:3], v[2:3]                  // 00000000AD40: 501C0402
	v_lshlrev_b32_e32 v1, 2, v1                                // 00000000AD44: 30020282
	global_load_tr4_b64 v[16:17], v[10:11], off                // 00000000AD48: EE1CC07C 00000010 0000000A
	global_load_tr6_b96 v[6:8], v[12:13], off                  // 00000000AD54: EE1D007C 00000006 0000000C
	global_load_tr8_b64 v[18:19], v[10:11], off                // 00000000AD60: EE16007C 00000012 0000000A
	global_load_tr16_b128 v[2:5], v[14:15], off                // 00000000AD6C: EE15C07C 00000002 0000000E
	s_wait_loadcnt 0x0                                         // 00000000AD78: BFC00000
	s_wait_storecnt 0x0                                        // 00000000AD7C: BFC10000
	s_clause 0x3                                               // 00000000AD80: BF850003
	global_store_b64 v0, v[16:17], s[0:1] scale_offset         // 00000000AD84: EE06C000 08010000 00000000
	global_store_b96 v1, v[6:8], s[0:1] offset:256             // 00000000AD90: EE070000 03000000 00010001
	global_store_b64 v0, v[18:19], s[0:1] offset:640 scale_offset// 00000000AD9C: EE06C000 09010000 00028000
	global_store_b128 v0, v[2:5], s[0:1] offset:896 scale_offset// 00000000ADA8: EE074000 01010000 00038000
	s_endpgm                                                   // 00000000ADB4: BFB00000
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

000000000000ae00 <gfx12_loads>:
	s_load_b128 s[0:3], s[0:1], 0x0                            // 00000000AE00: F4004000 F8000000
	v_dual_mov_b32 v19, 0 :: v_dual_lshlrev_b32 v2, 4, v0      // 00000000AE08: CA220080 13020084
	v_mul_u32_u24_e32 v1, 12, v0                               // 00000000AE10: 1602008C
	s_delay_alu instid0(VALU_DEP_2) | instskip(SKIP_1) | instid1(VALU_DEP_1)// 00000000AE14: BF8700A2
	v_dual_mov_b32 v3, v19 :: v_dual_lshlrev_b32 v18, 2, v0    // 00000000AE18: CA220113 03120082
	s_wait_kmcnt 0x0                                           // 00000000AE20: BFC70000
	v_add_nc_u64_e32 v[12:13], s[2:3], v[2:3]                  // 00000000AE24: 50180402
	global_load_monitor_b32 v14, v[12:13], off                 // 00000000AE28: EE1C007C 0000000E 0000000C
	flat_load_monitor_b64 v[16:17], v[12:13]                   // 00000000AE34: EC1C407C 00000010 0000000C
	global_load_monitor_b128 v[2:5], v[12:13], off             // 00000000AE40: EE1C807C 00000002 0000000C
	cluster_load_b32 v10, v[12:13], off                        // 00000000AE4C: EE19C07C 0000000A 0000000C
	cluster_load_b64 v[22:23], v[12:13], off                   // 00000000AE58: EE1A007C 00000016 0000000C
	cluster_load_b128 v[6:9], v[12:13], off                    // 00000000AE64: EE1A407C 00000006 0000000C
	s_wait_loadcnt 0x0                                         // 00000000AE70: BFC00000
	s_wait_storecnt 0x0                                        // 00000000AE74: BFC10000
	s_wait_dscnt 0x0                                           // 00000000AE78: BFC60000
	v_dual_lshlrev_b32 v1, 2, v1 :: v_dual_mov_b32 v15, v16    // 00000000AE7C: CF448082 00010110 0F000001
	v_dual_mov_b32 v16, v17 :: v_dual_mov_b32 v11, v22         // 00000000AE88: CA100111 100A0116
	v_dual_mov_b32 v12, v23 :: v_dual_mov_b32 v7, v9           // 00000000AE90: CA100117 0C060109
	s_clause 0x3                                               // 00000000AE98: BF850003
	global_store_b96 v1, v[14:16], s[0:1]                      // 00000000AE9C: EE070000 07000000 00000001
	global_store_b128 v1, v[2:5], s[0:1] offset:12             // 00000000AEA8: EE074000 01000000 00000C01
	global_store_b96 v1, v[10:12], s[0:1] offset:28            // 00000000AEB4: EE070000 05000000 00001C01
	global_store_b64 v1, v[6:7], s[0:1] offset:40              // 00000000AEC0: EE06C000 03000000 00002801
	v_add_nc_u64_e32 v[20:21], s[2:3], v[18:19]                // 00000000AECC: 50282402
	cluster_load_async_to_lds_b32 v18, v[20:21], off           // 00000000AED0: EE1AC07C 00000012 00000014
	s_wait_asynccnt 0x0                                        // 00000000AEDC: BFCA0000
	s_wait_storecnt 0x0                                        // 00000000AEE0: BFC10000
	s_barrier_signal -1                                        // 00000000AEE4: BE804EC1
	s_barrier_wait 0xffff                                      // 00000000AEE8: BF94FFFF
	s_wait_xcnt 0x0                                            // 00000000AEEC: BFC50000
	ds_load_b32 v1, v18                                        // 00000000AEF0: D8D80000 01000012
	s_wait_dscnt 0x0                                           // 00000000AEF8: BFC60000
	global_store_b32 v0, v1, s[0:1] offset:1536 scale_offset   // 00000000AEFC: EE068000 00810000 00060000
	s_wait_xcnt 0x0                                            // 00000000AF08: BFC50000
	global_load_addtid_b32 v1, s[2:3] offset:8                 // 00000000AF0C: EE0A0002 00000001 00000800
	global_store_addtid_b32 v0, s[0:1] offset:1792             // 00000000AF18: EE0A4000 00000000 00070000
	s_wait_loadcnt 0x0                                         // 00000000AF24: BFC00000
	s_wait_storecnt 0x0                                        // 00000000AF28: BFC10000
	tensor_stop                                                // 00000000AF2C: EE1BC07C 00000000 00000000
	global_store_b32 v0, v1, s[0:1] offset:1664 scale_offset   // 00000000AF38: EE068000 00810000 00068000
	s_endpgm                                                   // 00000000AF44: BFB00000
	s_nop 0                                                    // 00000000AF48: BF800000
	s_nop 0                                                    // 00000000AF4C: BF800000
	s_nop 0                                                    // 00000000AF50: BF800000
	s_nop 0                                                    // 00000000AF54: BF800000
	s_nop 0                                                    // 00000000AF58: BF800000
	s_nop 0                                                    // 00000000AF5C: BF800000
	s_nop 0                                                    // 00000000AF60: BF800000
	s_nop 0                                                    // 00000000AF64: BF800000
	s_nop 0                                                    // 00000000AF68: BF800000
	s_nop 0                                                    // 00000000AF6C: BF800000
	s_nop 0                                                    // 00000000AF70: BF800000
	s_nop 0                                                    // 00000000AF74: BF800000
	s_nop 0                                                    // 00000000AF78: BF800000
	s_nop 0                                                    // 00000000AF7C: BF800000
	s_nop 0                                                    // 00000000AF80: BF800000
	s_nop 0                                                    // 00000000AF84: BF800000
	s_nop 0                                                    // 00000000AF88: BF800000
	s_nop 0                                                    // 00000000AF8C: BF800000
	s_nop 0                                                    // 00000000AF90: BF800000
	s_nop 0                                                    // 00000000AF94: BF800000
	s_nop 0                                                    // 00000000AF98: BF800000
	s_nop 0                                                    // 00000000AF9C: BF800000
	s_nop 0                                                    // 00000000AFA0: BF800000
	s_nop 0                                                    // 00000000AFA4: BF800000
	s_nop 0                                                    // 00000000AFA8: BF800000
	s_nop 0                                                    // 00000000AFAC: BF800000
	s_nop 0                                                    // 00000000AFB0: BF800000
	s_nop 0                                                    // 00000000AFB4: BF800000
	s_nop 0                                                    // 00000000AFB8: BF800000
	s_nop 0                                                    // 00000000AFBC: BF800000
	s_nop 0                                                    // 00000000AFC0: BF800000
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

000000000000b000 <blocks>:
	v_dual_mov_b32 v1, 0 :: v_dual_mov_b32 v2, 1               // 00000000B000: CA100080 01020081
	v_dual_mov_b32 v3, 2 :: v_dual_mov_b32 v4, 3               // 00000000B008: CA100082 03040083
	v_mov_b32_e32 v5, 4                                        // 00000000B010: 7E0A0284
	s_clause 0x1                                               // 00000000B014: BF850001
	s_load_b128 s[4:7], s[0:1], 0x0                            // 00000000B018: F4004100 F8000000
	s_load_b64 s[2:3], s[0:1], 0x10                            // 00000000B020: F4002080 F8000010
	scratch_store_b32 off, v1, off scope:SCOPE_SYS             // 00000000B028: ED06807C 008C0000 00000000
	s_wait_storecnt 0x0                                        // 00000000B034: BFC10000
	scratch_store_b32 off, v2, off offset:4 scope:SCOPE_SYS    // 00000000B038: ED06807C 010C0000 00000400
	s_wait_storecnt 0x0                                        // 00000000B044: BFC10000
	scratch_store_b32 off, v3, off offset:8 scope:SCOPE_SYS    // 00000000B048: ED06807C 018C0000 00000800
	s_wait_storecnt 0x0                                        // 00000000B054: BFC10000
	scratch_store_b32 off, v4, off offset:12 scope:SCOPE_SYS   // 00000000B058: ED06807C 020C0000 00000C00
	s_wait_storecnt 0x0                                        // 00000000B064: BFC10000
	scratch_store_b32 off, v5, off offset:16 scope:SCOPE_SYS   // 00000000B068: ED06807C 028C0000 00001000
	s_wait_storecnt 0x0                                        // 00000000B074: BFC10000
	s_wait_xcnt 0x2                                            // 00000000B078: BFC50002
	v_dual_mov_b32 v2, 5 :: v_dual_mov_b32 v3, 6               // 00000000B07C: CA100085 02020086
	s_wait_xcnt 0x0                                            // 00000000B084: BFC50000
	v_dual_mov_b32 v4, 7 :: v_dual_mov_b32 v5, 8               // 00000000B088: CA100087 04040088
	v_mov_b32_e32 v6, 9                                        // 00000000B090: 7E0C0289
	scratch_store_b32 off, v2, off offset:20 scope:SCOPE_SYS   // 00000000B094: ED06807C 010C0000 00001400
	s_wait_storecnt 0x0                                        // 00000000B0A0: BFC10000
	scratch_store_b32 off, v3, off offset:24 scope:SCOPE_SYS   // 00000000B0A4: ED06807C 018C0000 00001800
	s_wait_storecnt 0x0                                        // 00000000B0B0: BFC10000
	scratch_store_b32 off, v4, off offset:28 scope:SCOPE_SYS   // 00000000B0B4: ED06807C 020C0000 00001C00
	s_wait_storecnt 0x0                                        // 00000000B0C0: BFC10000
	scratch_store_b32 off, v5, off offset:32 scope:SCOPE_SYS   // 00000000B0C4: ED06807C 028C0000 00002000
	s_wait_storecnt 0x0                                        // 00000000B0D0: BFC10000
	scratch_store_b32 off, v6, off offset:36 scope:SCOPE_SYS   // 00000000B0D4: ED06807C 030C0000 00002400
	s_wait_storecnt 0x0                                        // 00000000B0E0: BFC10000
	s_wait_xcnt 0x3                                            // 00000000B0E4: BFC50003
	v_dual_mov_b32 v2, 10 :: v_dual_mov_b32 v3, 11             // 00000000B0E8: CA10008A 0202008B
	s_wait_xcnt 0x1                                            // 00000000B0F0: BFC50001
	v_dual_mov_b32 v4, 12 :: v_dual_mov_b32 v5, 13             // 00000000B0F4: CA10008C 0404008D
	s_wait_xcnt 0x0                                            // 00000000B0FC: BFC50000
	v_mov_b32_e32 v6, 14                                       // 00000000B100: 7E0C028E
	scratch_store_b32 off, v2, off offset:40 scope:SCOPE_SYS   // 00000000B104: ED06807C 010C0000 00002800
	s_wait_storecnt 0x0                                        // 00000000B110: BFC10000
	scratch_store_b32 off, v3, off offset:44 scope:SCOPE_SYS   // 00000000B114: ED06807C 018C0000 00002C00
	s_wait_storecnt 0x0                                        // 00000000B120: BFC10000
	scratch_store_b32 off, v4, off offset:48 scope:SCOPE_SYS   // 00000000B124: ED06807C 020C0000 00003000
	s_wait_storecnt 0x0                                        // 00000000B130: BFC10000
	scratch_store_b32 off, v5, off offset:52 scope:SCOPE_SYS   // 00000000B134: ED06807C 028C0000 00003400
	s_wait_storecnt 0x0                                        // 00000000B140: BFC10000
	scratch_store_b32 off, v6, off offset:56 scope:SCOPE_SYS   // 00000000B144: ED06807C 030C0000 00003800
	s_wait_storecnt 0x0                                        // 00000000B150: BFC10000
	s_wait_xcnt 0x3                                            // 00000000B154: BFC50003
	v_dual_mov_b32 v2, 15 :: v_dual_mov_b32 v3, 16             // 00000000B158: CA10008F 02020090
	s_wait_xcnt 0x1                                            // 00000000B160: BFC50001
	v_dual_mov_b32 v4, 17 :: v_dual_mov_b32 v5, 18             // 00000000B164: CA100091 04040092
	s_wait_xcnt 0x0                                            // 00000000B16C: BFC50000
	v_mov_b32_e32 v6, 19                                       // 00000000B170: 7E0C0293
	scratch_store_b32 off, v2, off offset:60 scope:SCOPE_SYS   // 00000000B174: ED06807C 010C0000 00003C00
	s_wait_storecnt 0x0                                        // 00000000B180: BFC10000
	scratch_store_b32 off, v3, off offset:64 scope:SCOPE_SYS   // 00000000B184: ED06807C 018C0000 00004000
	s_wait_storecnt 0x0                                        // 00000000B190: BFC10000
	scratch_store_b32 off, v4, off offset:68 scope:SCOPE_SYS   // 00000000B194: ED06807C 020C0000 00004400
	s_wait_storecnt 0x0                                        // 00000000B1A0: BFC10000
	scratch_store_b32 off, v5, off offset:72 scope:SCOPE_SYS   // 00000000B1A4: ED06807C 028C0000 00004800
	s_wait_storecnt 0x0                                        // 00000000B1B0: BFC10000
	scratch_store_b32 off, v6, off offset:76 scope:SCOPE_SYS   // 00000000B1B4: ED06807C 030C0000 00004C00
	s_wait_storecnt 0x0                                        // 00000000B1C0: BFC10000
	s_wait_xcnt 0x3                                            // 00000000B1C4: BFC50003
	v_dual_mov_b32 v2, 20 :: v_dual_mov_b32 v3, 21             // 00000000B1C8: CA100094 02020095
	s_wait_xcnt 0x1                                            // 00000000B1D0: BFC50001
	v_dual_mov_b32 v4, 22 :: v_dual_mov_b32 v5, 23             // 00000000B1D4: CA100096 04040097
	s_wait_xcnt 0x0                                            // 00000000B1DC: BFC50000
	v_mov_b32_e32 v6, 24                                       // 00000000B1E0: 7E0C0298
	scratch_store_b32 off, v2, off offset:80 scope:SCOPE_SYS   // 00000000B1E4: ED06807C 010C0000 00005000
	s_wait_storecnt 0x0                                        // 00000000B1F0: BFC10000
	scratch_store_b32 off, v3, off offset:84 scope:SCOPE_SYS   // 00000000B1F4: ED06807C 018C0000 00005400
	s_wait_storecnt 0x0                                        // 00000000B200: BFC10000
	scratch_store_b32 off, v4, off offset:88 scope:SCOPE_SYS   // 00000000B204: ED06807C 020C0000 00005800
	s_wait_storecnt 0x0                                        // 00000000B210: BFC10000
	scratch_store_b32 off, v5, off offset:92 scope:SCOPE_SYS   // 00000000B214: ED06807C 028C0000 00005C00
	s_wait_storecnt 0x0                                        // 00000000B220: BFC10000
	scratch_store_b32 off, v6, off offset:96 scope:SCOPE_SYS   // 00000000B224: ED06807C 030C0000 00006000
	s_wait_storecnt 0x0                                        // 00000000B230: BFC10000
	s_wait_xcnt 0x3                                            // 00000000B234: BFC50003
	v_dual_mov_b32 v2, 25 :: v_dual_mov_b32 v3, 26             // 00000000B238: CA100099 0202009A
	s_wait_xcnt 0x1                                            // 00000000B240: BFC50001
	v_dual_mov_b32 v4, 27 :: v_dual_mov_b32 v5, 28             // 00000000B244: CA10009B 0404009C
	s_wait_xcnt 0x0                                            // 00000000B24C: BFC50000
	v_mov_b32_e32 v6, 29                                       // 00000000B250: 7E0C029D
	scratch_store_b32 off, v2, off offset:100 scope:SCOPE_SYS  // 00000000B254: ED06807C 010C0000 00006400
	s_wait_storecnt 0x0                                        // 00000000B260: BFC10000
	scratch_store_b32 off, v3, off offset:104 scope:SCOPE_SYS  // 00000000B264: ED06807C 018C0000 00006800
	s_wait_storecnt 0x0                                        // 00000000B270: BFC10000
	scratch_store_b32 off, v4, off offset:108 scope:SCOPE_SYS  // 00000000B274: ED06807C 020C0000 00006C00
	s_wait_storecnt 0x0                                        // 00000000B280: BFC10000
	scratch_store_b32 off, v5, off offset:112 scope:SCOPE_SYS  // 00000000B284: ED06807C 028C0000 00007000
	s_wait_storecnt 0x0                                        // 00000000B290: BFC10000
	scratch_store_b32 off, v6, off offset:116 scope:SCOPE_SYS  // 00000000B294: ED06807C 030C0000 00007400
	s_wait_storecnt 0x0                                        // 00000000B2A0: BFC10000
	s_wait_xcnt 0x3                                            // 00000000B2A4: BFC50003
	v_dual_mov_b32 v2, 30 :: v_dual_mov_b32 v3, 31             // 00000000B2A8: CA10009E 0202009F
	s_wait_xcnt 0x1                                            // 00000000B2B0: BFC50001
	v_dual_mov_b32 v4, 32 :: v_dual_mov_b32 v5, 33             // 00000000B2B4: CA1000A0 040400A1
	s_wait_xcnt 0x0                                            // 00000000B2BC: BFC50000
	v_mov_b32_e32 v6, 34                                       // 00000000B2C0: 7E0C02A2
	scratch_store_b32 off, v2, off offset:120 scope:SCOPE_SYS  // 00000000B2C4: ED06807C 010C0000 00007800
	s_wait_storecnt 0x0                                        // 00000000B2D0: BFC10000
	scratch_store_b32 off, v3, off offset:124 scope:SCOPE_SYS  // 00000000B2D4: ED06807C 018C0000 00007C00
	s_wait_storecnt 0x0                                        // 00000000B2E0: BFC10000
	scratch_store_b32 off, v4, off offset:128 scope:SCOPE_SYS  // 00000000B2E4: ED06807C 020C0000 00008000
	s_wait_storecnt 0x0                                        // 00000000B2F0: BFC10000
	scratch_store_b32 off, v5, off offset:132 scope:SCOPE_SYS  // 00000000B2F4: ED06807C 028C0000 00008400
	s_wait_storecnt 0x0                                        // 00000000B300: BFC10000
	scratch_store_b32 off, v6, off offset:136 scope:SCOPE_SYS  // 00000000B304: ED06807C 030C0000 00008800
	s_wait_storecnt 0x0                                        // 00000000B310: BFC10000
	s_wait_xcnt 0x3                                            // 00000000B314: BFC50003
	v_dual_mov_b32 v2, 35 :: v_dual_mov_b32 v3, 36             // 00000000B318: CA1000A3 020200A4
	s_wait_xcnt 0x2                                            // 00000000B320: BFC50002
	v_dual_mov_b32 v4, 37 :: v_dual_lshlrev_b32 v0, 7, v0      // 00000000B324: CF2110A5 00000087 00000004
	s_wait_xcnt 0x0                                            // 00000000B330: BFC50000
	v_dual_mov_b32 v5, 38 :: v_dual_mov_b32 v6, 39             // 00000000B334: CA1000A6 050600A7
	scratch_store_b32 off, v2, off offset:140 scope:SCOPE_SYS  // 00000000B33C: ED06807C 010C0000 00008C00
	s_wait_storecnt 0x0                                        // 00000000B348: BFC10000
	scratch_store_b32 off, v3, off offset:144 scope:SCOPE_SYS  // 00000000B34C: ED06807C 018C0000 00009000
	s_wait_storecnt 0x0                                        // 00000000B358: BFC10000
	scratch_store_b32 off, v4, off offset:148 scope:SCOPE_SYS  // 00000000B35C: ED06807C 020C0000 00009400
	s_wait_storecnt 0x0                                        // 00000000B368: BFC10000
	scratch_store_b32 off, v5, off offset:152 scope:SCOPE_SYS  // 00000000B36C: ED06807C 028C0000 00009800
	s_wait_storecnt 0x0                                        // 00000000B378: BFC10000
	scratch_store_b32 off, v6, off offset:156 scope:SCOPE_SYS  // 00000000B37C: ED06807C 030C0000 00009C00
	s_wait_storecnt 0x0                                        // 00000000B388: BFC10000
	s_wait_kmcnt 0x0                                           // 00000000B38C: BFC70000
	s_load_b64 s[0:1], s[2:3], 0x0                             // 00000000B390: F4002001 F8000000
	v_add_nc_u64_e32 v[2:3], s[6:7], v[0:1]                    // 00000000B398: 50040006
	v_add_nc_u64_e32 v[4:5], s[4:5], v[0:1]                    // 00000000B39C: 50080004
	s_wait_kmcnt 0x0                                           // 00000000B3A0: BFC70000
	v_mov_b32_e32 v40, 0x3e8                                   // 00000000B3A4: 7E5002FF 000003E8
	v_mov_b32_e32 v41, 0x3e9                                   // 00000000B3AC: 7E5202FF 000003E9
	v_mov_b32_e32 v42, 0x3ea                                   // 00000000B3B4: 7E5402FF 000003EA
	v_mov_b32_e32 v43, 0x3eb                                   // 00000000B3BC: 7E5602FF 000003EB
	v_mov_b32_e32 v44, 0x3ec                                   // 00000000B3C4: 7E5802FF 000003EC
	v_mov_b32_e32 v45, 0x3ed                                   // 00000000B3CC: 7E5A02FF 000003ED
	v_mov_b32_e32 v46, 0x3ee                                   // 00000000B3D4: 7E5C02FF 000003EE
	v_mov_b32_e32 v47, 0x3ef                                   // 00000000B3DC: 7E5E02FF 000003EF
	v_mov_b32_e32 v48, 0x3f0                                   // 00000000B3E4: 7E6002FF 000003F0
	v_mov_b32_e32 v49, 0x3f1                                   // 00000000B3EC: 7E6202FF 000003F1
	v_mov_b32_e32 v50, 0x3f2                                   // 00000000B3F4: 7E6402FF 000003F2
	v_mov_b32_e32 v51, 0x3f3                                   // 00000000B3FC: 7E6602FF 000003F3
	v_mov_b32_e32 v52, 0x3f4                                   // 00000000B404: 7E6802FF 000003F4
	v_mov_b32_e32 v53, 0x3f5                                   // 00000000B40C: 7E6A02FF 000003F5
	v_mov_b32_e32 v54, 0x3f6                                   // 00000000B414: 7E6C02FF 000003F6
	v_mov_b32_e32 v55, 0x3f7                                   // 00000000B41C: 7E6E02FF 000003F7
	v_mov_b32_e32 v56, 0x3f8                                   // 00000000B424: 7E7002FF 000003F8
	v_mov_b32_e32 v57, 0x3f9                                   // 00000000B42C: 7E7202FF 000003F9
	v_mov_b32_e32 v58, 0x3fa                                   // 00000000B434: 7E7402FF 000003FA
	v_mov_b32_e32 v59, 0x3fb                                   // 00000000B43C: 7E7602FF 000003FB
	v_mov_b32_e32 v60, 0x3fc                                   // 00000000B444: 7E7802FF 000003FC
	v_mov_b32_e32 v61, 0x3fd                                   // 00000000B44C: 7E7A02FF 000003FD
	v_mov_b32_e32 v62, 0x3fe                                   // 00000000B454: 7E7C02FF 000003FE
	v_mov_b32_e32 v63, 0x3ff                                   // 00000000B45C: 7E7E02FF 000003FF
	v_mov_b32_e32 v64, 0x400                                   // 00000000B464: 7E8002FF 00000400
	v_mov_b32_e32 v65, 0x401                                   // 00000000B46C: 7E8202FF 00000401
	v_mov_b32_e32 v66, 0x402                                   // 00000000B474: 7E8402FF 00000402
	v_mov_b32_e32 v67, 0x403                                   // 00000000B47C: 7E8602FF 00000403
	v_mov_b32_e32 v68, 0x404                                   // 00000000B484: 7E8802FF 00000404
	v_mov_b32_e32 v69, 0x405                                   // 00000000B48C: 7E8A02FF 00000405
	v_mov_b32_e32 v70, 0x406                                   // 00000000B494: 7E8C02FF 00000406
	v_mov_b32_e32 v71, 0x407                                   // 00000000B49C: 7E8E02FF 00000407
	s_mov_b32 m0, s0                                           // 00000000B4A4: BEFD0000
	global_load_block v[40:71], v[2:3], off                    // 00000000B4A8: EE14C07C 00000028 00000002
	s_wait_loadcnt 0x0                                         // 00000000B4B4: BFC00000
	s_mov_b32 m0, s1                                           // 00000000B4B8: BEFD0001
	scratch_store_block v1, v[40:71], off                      // 00000000B4BC: ED15007C 14020000 00000001
	s_wait_storecnt 0x0                                        // 00000000B4C8: BFC10000
	v_mov_b32_e32 v40, 0x7d0                                   // 00000000B4CC: 7E5002FF 000007D0
	v_mov_b32_e32 v41, 0x7d1                                   // 00000000B4D4: 7E5202FF 000007D1
	v_mov_b32_e32 v42, 0x7d2                                   // 00000000B4DC: 7E5402FF 000007D2
	v_mov_b32_e32 v43, 0x7d3                                   // 00000000B4E4: 7E5602FF 000007D3
	v_mov_b32_e32 v44, 0x7d4                                   // 00000000B4EC: 7E5802FF 000007D4
	v_mov_b32_e32 v45, 0x7d5                                   // 00000000B4F4: 7E5A02FF 000007D5
	v_mov_b32_e32 v46, 0x7d6                                   // 00000000B4FC: 7E5C02FF 000007D6
	v_mov_b32_e32 v47, 0x7d7                                   // 00000000B504: 7E5E02FF 000007D7
	v_mov_b32_e32 v48, 0x7d8                                   // 00000000B50C: 7E6002FF 000007D8
	v_mov_b32_e32 v49, 0x7d9                                   // 00000000B514: 7E6202FF 000007D9
	v_mov_b32_e32 v50, 0x7da                                   // 00000000B51C: 7E6402FF 000007DA
	v_mov_b32_e32 v51, 0x7db                                   // 00000000B524: 7E6602FF 000007DB
	v_mov_b32_e32 v52, 0x7dc                                   // 00000000B52C: 7E6802FF 000007DC
	v_mov_b32_e32 v53, 0x7dd                                   // 00000000B534: 7E6A02FF 000007DD
	v_mov_b32_e32 v54, 0x7de                                   // 00000000B53C: 7E6C02FF 000007DE
	v_mov_b32_e32 v55, 0x7df                                   // 00000000B544: 7E6E02FF 000007DF
	v_mov_b32_e32 v56, 0x7e0                                   // 00000000B54C: 7E7002FF 000007E0
	v_mov_b32_e32 v57, 0x7e1                                   // 00000000B554: 7E7202FF 000007E1
	v_mov_b32_e32 v58, 0x7e2                                   // 00000000B55C: 7E7402FF 000007E2
	v_mov_b32_e32 v59, 0x7e3                                   // 00000000B564: 7E7602FF 000007E3
	v_mov_b32_e32 v60, 0x7e4                                   // 00000000B56C: 7E7802FF 000007E4
	v_mov_b32_e32 v61, 0x7e5                                   // 00000000B574: 7E7A02FF 000007E5
	v_mov_b32_e32 v62, 0x7e6                                   // 00000000B57C: 7E7C02FF 000007E6
	v_mov_b32_e32 v63, 0x7e7                                   // 00000000B584: 7E7E02FF 000007E7
	v_mov_b32_e32 v64, 0x7e8                                   // 00000000B58C: 7E8002FF 000007E8
	v_mov_b32_e32 v65, 0x7e9                                   // 00000000B594: 7E8202FF 000007E9
	v_mov_b32_e32 v66, 0x7ea                                   // 00000000B59C: 7E8402FF 000007EA
	v_mov_b32_e32 v67, 0x7eb                                   // 00000000B5A4: 7E8602FF 000007EB
	v_mov_b32_e32 v68, 0x7ec                                   // 00000000B5AC: 7E8802FF 000007EC
	v_mov_b32_e32 v69, 0x7ed                                   // 00000000B5B4: 7E8A02FF 000007ED
	v_mov_b32_e32 v70, 0x7ee                                   // 00000000B5BC: 7E8C02FF 000007EE
	v_mov_b32_e32 v71, 0x7ef                                   // 00000000B5C4: 7E8E02FF 000007EF
	scratch_load_block v[40:71], v1, off                       // 00000000B5CC: ED14C07C 00020028 00000001
	s_wait_loadcnt 0x0                                         // 00000000B5D8: BFC00000
	s_mov_b32 m0, -1                                           // 00000000B5DC: BEFD00C1
	global_store_block v[4:5], v[40:71], off                   // 00000000B5E0: EE15007C 14000000 00000004
	s_wait_storecnt 0x0                                        // 00000000B5EC: BFC10000
	s_endpgm                                                   // 00000000B5F0: BFB00000
	s_code_end                                                 // 00000000B5F4: BF9F0000
	s_code_end                                                 // 00000000B5F8: BF9F0000
	s_code_end                                                 // 00000000B5FC: BF9F0000
	s_code_end                                                 // 00000000B600: BF9F0000
	s_code_end                                                 // 00000000B604: BF9F0000
	s_code_end                                                 // 00000000B608: BF9F0000
	s_code_end                                                 // 00000000B60C: BF9F0000
	s_code_end                                                 // 00000000B610: BF9F0000
	s_code_end                                                 // 00000000B614: BF9F0000
	s_code_end                                                 // 00000000B618: BF9F0000
	s_code_end                                                 // 00000000B61C: BF9F0000
	s_code_end                                                 // 00000000B620: BF9F0000
	s_code_end                                                 // 00000000B624: BF9F0000
	s_code_end                                                 // 00000000B628: BF9F0000
	s_code_end                                                 // 00000000B62C: BF9F0000
	s_code_end                                                 // 00000000B630: BF9F0000
	s_code_end                                                 // 00000000B634: BF9F0000
	s_code_end                                                 // 00000000B638: BF9F0000
	s_code_end                                                 // 00000000B63C: BF9F0000
	s_code_end                                                 // 00000000B640: BF9F0000
	s_code_end                                                 // 00000000B644: BF9F0000
	s_code_end                                                 // 00000000B648: BF9F0000
	s_code_end                                                 // 00000000B64C: BF9F0000
	s_code_end                                                 // 00000000B650: BF9F0000
	s_code_end                                                 // 00000000B654: BF9F0000
	s_code_end                                                 // 00000000B658: BF9F0000
	s_code_end                                                 // 00000000B65C: BF9F0000
	s_code_end                                                 // 00000000B660: BF9F0000
	s_code_end                                                 // 00000000B664: BF9F0000
	s_code_end                                                 // 00000000B668: BF9F0000
	s_code_end                                                 // 00000000B66C: BF9F0000
	s_code_end                                                 // 00000000B670: BF9F0000
	s_code_end                                                 // 00000000B674: BF9F0000
	s_code_end                                                 // 00000000B678: BF9F0000
	s_code_end                                                 // 00000000B67C: BF9F0000
	s_code_end                                                 // 00000000B680: BF9F0000
	s_code_end                                                 // 00000000B684: BF9F0000
	s_code_end                                                 // 00000000B688: BF9F0000
	s_code_end                                                 // 00000000B68C: BF9F0000
	s_code_end                                                 // 00000000B690: BF9F0000
	s_code_end                                                 // 00000000B694: BF9F0000
	s_code_end                                                 // 00000000B698: BF9F0000
	s_code_end                                                 // 00000000B69C: BF9F0000
	s_code_end                                                 // 00000000B6A0: BF9F0000
	s_code_end                                                 // 00000000B6A4: BF9F0000
	s_code_end                                                 // 00000000B6A8: BF9F0000
	s_code_end                                                 // 00000000B6AC: BF9F0000
	s_code_end                                                 // 00000000B6B0: BF9F0000
	s_code_end                                                 // 00000000B6B4: BF9F0000
	s_code_end                                                 // 00000000B6B8: BF9F0000
	s_code_end                                                 // 00000000B6BC: BF9F0000
	s_code_end                                                 // 00000000B6C0: BF9F0000
	s_code_end                                                 // 00000000B6C4: BF9F0000
	s_code_end                                                 // 00000000B6C8: BF9F0000
	s_code_end                                                 // 00000000B6CC: BF9F0000
	s_code_end                                                 // 00000000B6D0: BF9F0000
	s_code_end                                                 // 00000000B6D4: BF9F0000
	s_code_end                                                 // 00000000B6D8: BF9F0000
	s_code_end                                                 // 00000000B6DC: BF9F0000
	s_code_end                                                 // 00000000B6E0: BF9F0000
	s_code_end                                                 // 00000000B6E4: BF9F0000
	s_code_end                                                 // 00000000B6E8: BF9F0000
	s_code_end                                                 // 00000000B6EC: BF9F0000
	s_code_end                                                 // 00000000B6F0: BF9F0000
	s_code_end                                                 // 00000000B6F4: BF9F0000
	s_code_end                                                 // 00000000B6F8: BF9F0000
	s_code_end                                                 // 00000000B6FC: BF9F0000
	s_code_end                                                 // 00000000B700: BF9F0000
	s_code_end                                                 // 00000000B704: BF9F0000
	s_code_end                                                 // 00000000B708: BF9F0000
	s_code_end                                                 // 00000000B70C: BF9F0000
	s_code_end                                                 // 00000000B710: BF9F0000
	s_code_end                                                 // 00000000B714: BF9F0000
	s_code_end                                                 // 00000000B718: BF9F0000
	s_code_end                                                 // 00000000B71C: BF9F0000
	s_code_end                                                 // 00000000B720: BF9F0000
	s_code_end                                                 // 00000000B724: BF9F0000
	s_code_end                                                 // 00000000B728: BF9F0000
	s_code_end                                                 // 00000000B72C: BF9F0000
	s_code_end                                                 // 00000000B730: BF9F0000
	s_code_end                                                 // 00000000B734: BF9F0000
	s_code_end                                                 // 00000000B738: BF9F0000
	s_code_end                                                 // 00000000B73C: BF9F0000
	s_code_end                                                 // 00000000B740: BF9F0000
	s_code_end                                                 // 00000000B744: BF9F0000
	s_code_end                                                 // 00000000B748: BF9F0000
	s_code_end                                                 // 00000000B74C: BF9F0000
	s_code_end                                                 // 00000000B750: BF9F0000
	s_code_end                                                 // 00000000B754: BF9F0000
	s_code_end                                                 // 00000000B758: BF9F0000
	s_code_end                                                 // 00000000B75C: BF9F0000
	s_code_end                                                 // 00000000B760: BF9F0000
	s_code_end                                                 // 00000000B764: BF9F0000
	s_code_end                                                 // 00000000B768: BF9F0000
	s_code_end                                                 // 00000000B76C: BF9F0000
	s_code_end                                                 // 00000000B770: BF9F0000
	s_code_end                                                 // 00000000B774: BF9F0000
	s_code_end                                                 // 00000000B778: BF9F0000
	s_code_end                                                 // 00000000B77C: BF9F0000
