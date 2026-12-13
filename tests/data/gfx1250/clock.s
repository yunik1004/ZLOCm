
/data/gfx1250/clock.co:	file format elf64-amdgpu

Disassembly of section .text:

0000000000001600 <clocks>:
	s_load_b32 s8, s[0:1], 0x8                                 // 000000001600: F4000200 F8000008
	s_get_shader_cycles_u64 s[4:5]                             // 000000001608: BE840600
	s_sendmsg_rtn_b64 s[6:7], sendmsg(MSG_RTN_GET_REALTIME)    // 00000000160C: BE864D83
	s_mov_b64 s[2:3], 1                                        // 000000001610: BE820181
	s_wait_kmcnt 0x0                                           // 000000001614: BFC70000
	s_cmp_lt_i32 s8, 1                                         // 000000001618: BF048108
	s_cbranch_scc1 9                                           // 00000000161C: BFA20009 <clocks+0x44>
	s_add_co_i32 s8, s8, -1                                    // 000000001620: 8108C108
	s_mul_u64 s[2:3], s[2:3], lit64(0x5851f42d4c957f2d)        // 000000001624: AA82FE02 4C957F2D 5851F42D
	s_cmp_eq_u32 s8, 0                                         // 000000001630: BF068008
	s_add_nc_u64 s[2:3], s[2:3], lit64(0x14057b7ef767814f)     // 000000001634: A982FE02 F767814F 14057B7E
	s_cbranch_scc0 65527                                       // 000000001640: BFA1FFF7 <clocks+0x20>
	s_get_shader_cycles_u64 s[8:9]                             // 000000001644: BE880600
	s_sendmsg_rtn_b64 s[10:11], sendmsg(MSG_RTN_GET_REALTIME)  // 000000001648: BE8A4D83
	s_mov_b32 s12, exec_lo                                     // 00000000164C: BE8C007E
	v_cmpx_eq_u32_e32 0, v0                                    // 000000001650: 7D940080
	s_cbranch_execz 19                                         // 000000001654: BFA50013 <clocks+0xa4>
	s_load_b64 s[0:1], s[0:1], 0x0                             // 000000001658: F4002000 F8000000
	s_sub_nc_u64 s[4:5], s[8:9], s[4:5]                        // 000000001660: AA040408
	s_wait_kmcnt 0x0                                           // 000000001664: BFC70000
	s_sub_nc_u64 s[6:7], s[10:11], s[6:7]                      // 000000001668: AA06060A
	v_mov_b64_e32 v[4:5], s[2:3]                               // 00000000166C: 7E083A02
	v_dual_mov_b32 v6, 0 :: v_dual_mov_b32 v0, s4              // 000000001670: CF208080 00000004 00000006
	v_dual_mov_b32 v1, s5 :: v_dual_mov_b32 v2, s6             // 00000000167C: CA100005 01020006
	v_mov_b32_e32 v3, s7                                       // 000000001684: 7E060207
	s_clause 0x1                                               // 000000001688: BF850001
	global_store_b128 v6, v[0:3], s[0:1]                       // 00000000168C: EE074000 00000000 00000006
	global_store_b64 v6, v[4:5], s[0:1] offset:16              // 000000001698: EE06C000 02000000 00001006
	s_endpgm                                                   // 0000000016A4: BFB00000
	s_code_end                                                 // 0000000016A8: BF9F0000
	s_code_end                                                 // 0000000016AC: BF9F0000
	s_code_end                                                 // 0000000016B0: BF9F0000
	s_code_end                                                 // 0000000016B4: BF9F0000
	s_code_end                                                 // 0000000016B8: BF9F0000
	s_code_end                                                 // 0000000016BC: BF9F0000
	s_code_end                                                 // 0000000016C0: BF9F0000
	s_code_end                                                 // 0000000016C4: BF9F0000
	s_code_end                                                 // 0000000016C8: BF9F0000
	s_code_end                                                 // 0000000016CC: BF9F0000
	s_code_end                                                 // 0000000016D0: BF9F0000
	s_code_end                                                 // 0000000016D4: BF9F0000
	s_code_end                                                 // 0000000016D8: BF9F0000
	s_code_end                                                 // 0000000016DC: BF9F0000
	s_code_end                                                 // 0000000016E0: BF9F0000
	s_code_end                                                 // 0000000016E4: BF9F0000
	s_code_end                                                 // 0000000016E8: BF9F0000
	s_code_end                                                 // 0000000016EC: BF9F0000
	s_code_end                                                 // 0000000016F0: BF9F0000
	s_code_end                                                 // 0000000016F4: BF9F0000
	s_code_end                                                 // 0000000016F8: BF9F0000
	s_code_end                                                 // 0000000016FC: BF9F0000
	s_code_end                                                 // 000000001700: BF9F0000
	s_code_end                                                 // 000000001704: BF9F0000
	s_code_end                                                 // 000000001708: BF9F0000
	s_code_end                                                 // 00000000170C: BF9F0000
	s_code_end                                                 // 000000001710: BF9F0000
	s_code_end                                                 // 000000001714: BF9F0000
	s_code_end                                                 // 000000001718: BF9F0000
	s_code_end                                                 // 00000000171C: BF9F0000
	s_code_end                                                 // 000000001720: BF9F0000
	s_code_end                                                 // 000000001724: BF9F0000
	s_code_end                                                 // 000000001728: BF9F0000
	s_code_end                                                 // 00000000172C: BF9F0000
	s_code_end                                                 // 000000001730: BF9F0000
	s_code_end                                                 // 000000001734: BF9F0000
	s_code_end                                                 // 000000001738: BF9F0000
	s_code_end                                                 // 00000000173C: BF9F0000
	s_code_end                                                 // 000000001740: BF9F0000
	s_code_end                                                 // 000000001744: BF9F0000
	s_code_end                                                 // 000000001748: BF9F0000
	s_code_end                                                 // 00000000174C: BF9F0000
	s_code_end                                                 // 000000001750: BF9F0000
	s_code_end                                                 // 000000001754: BF9F0000
	s_code_end                                                 // 000000001758: BF9F0000
	s_code_end                                                 // 00000000175C: BF9F0000
	s_code_end                                                 // 000000001760: BF9F0000
	s_code_end                                                 // 000000001764: BF9F0000
	s_code_end                                                 // 000000001768: BF9F0000
	s_code_end                                                 // 00000000176C: BF9F0000
	s_code_end                                                 // 000000001770: BF9F0000
	s_code_end                                                 // 000000001774: BF9F0000
	s_code_end                                                 // 000000001778: BF9F0000
	s_code_end                                                 // 00000000177C: BF9F0000
	s_code_end                                                 // 000000001780: BF9F0000
	s_code_end                                                 // 000000001784: BF9F0000
	s_code_end                                                 // 000000001788: BF9F0000
	s_code_end                                                 // 00000000178C: BF9F0000
	s_code_end                                                 // 000000001790: BF9F0000
	s_code_end                                                 // 000000001794: BF9F0000
	s_code_end                                                 // 000000001798: BF9F0000
	s_code_end                                                 // 00000000179C: BF9F0000
	s_code_end                                                 // 0000000017A0: BF9F0000
	s_code_end                                                 // 0000000017A4: BF9F0000
	s_code_end                                                 // 0000000017A8: BF9F0000
	s_code_end                                                 // 0000000017AC: BF9F0000
	s_code_end                                                 // 0000000017B0: BF9F0000
	s_code_end                                                 // 0000000017B4: BF9F0000
	s_code_end                                                 // 0000000017B8: BF9F0000
	s_code_end                                                 // 0000000017BC: BF9F0000
	s_code_end                                                 // 0000000017C0: BF9F0000
	s_code_end                                                 // 0000000017C4: BF9F0000
	s_code_end                                                 // 0000000017C8: BF9F0000
	s_code_end                                                 // 0000000017CC: BF9F0000
	s_code_end                                                 // 0000000017D0: BF9F0000
	s_code_end                                                 // 0000000017D4: BF9F0000
	s_code_end                                                 // 0000000017D8: BF9F0000
	s_code_end                                                 // 0000000017DC: BF9F0000
	s_code_end                                                 // 0000000017E0: BF9F0000
	s_code_end                                                 // 0000000017E4: BF9F0000
	s_code_end                                                 // 0000000017E8: BF9F0000
	s_code_end                                                 // 0000000017EC: BF9F0000
	s_code_end                                                 // 0000000017F0: BF9F0000
	s_code_end                                                 // 0000000017F4: BF9F0000
	s_code_end                                                 // 0000000017F8: BF9F0000
	s_code_end                                                 // 0000000017FC: BF9F0000
	s_code_end                                                 // 000000001800: BF9F0000
	s_code_end                                                 // 000000001804: BF9F0000
	s_code_end                                                 // 000000001808: BF9F0000
	s_code_end                                                 // 00000000180C: BF9F0000
	s_code_end                                                 // 000000001810: BF9F0000
	s_code_end                                                 // 000000001814: BF9F0000
	s_code_end                                                 // 000000001818: BF9F0000
	s_code_end                                                 // 00000000181C: BF9F0000
	s_code_end                                                 // 000000001820: BF9F0000
	s_code_end                                                 // 000000001824: BF9F0000
	s_code_end                                                 // 000000001828: BF9F0000
	s_code_end                                                 // 00000000182C: BF9F0000
	s_code_end                                                 // 000000001830: BF9F0000
	s_code_end                                                 // 000000001834: BF9F0000
	s_code_end                                                 // 000000001838: BF9F0000
	s_code_end                                                 // 00000000183C: BF9F0000
	s_code_end                                                 // 000000001840: BF9F0000
	s_code_end                                                 // 000000001844: BF9F0000
	s_code_end                                                 // 000000001848: BF9F0000
	s_code_end                                                 // 00000000184C: BF9F0000
	s_code_end                                                 // 000000001850: BF9F0000
	s_code_end                                                 // 000000001854: BF9F0000
	s_code_end                                                 // 000000001858: BF9F0000
	s_code_end                                                 // 00000000185C: BF9F0000
	s_code_end                                                 // 000000001860: BF9F0000
	s_code_end                                                 // 000000001864: BF9F0000
	s_code_end                                                 // 000000001868: BF9F0000
	s_code_end                                                 // 00000000186C: BF9F0000
	s_code_end                                                 // 000000001870: BF9F0000
	s_code_end                                                 // 000000001874: BF9F0000
	s_code_end                                                 // 000000001878: BF9F0000
	s_code_end                                                 // 00000000187C: BF9F0000
