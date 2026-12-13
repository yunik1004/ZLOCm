
/data/gfx950/hostcall.co:	file format elf64-amdgpu

Disassembly of section .text:

0000000000002000 <print>:
	s_load_dword s3, s[0:1], 0x24                              // 000000002000: C00200C0 00000024
	s_load_dword s6, s[0:1], 0x0                               // 000000002008: C0020180 00000000
	s_add_u32 s4, s0, 24                                       // 000000002010: 80049800
	s_addc_u32 s5, s1, 0                                       // 000000002014: 82058001
	s_waitcnt lgkmcnt(0)                                       // 000000002018: BF8CC07F
	s_and_b32 s3, s3, 0xffff                                   // 00000000201C: 8603FF03 0000FFFF
	s_mul_i32 s2, s2, s3                                       // 000000002024: 92020302
	v_add_u32_e32 v2, s2, v0                                   // 000000002028: 68040002
	v_cmp_gt_i32_e32 vcc, s6, v2                               // 00000000202C: 7D880406
	s_and_saveexec_b64 s[2:3], vcc                             // 000000002030: BE82206A
	s_cbranch_execz 4367                                       // 000000002034: BF88110F <print+0x4474>
	s_load_dwordx2 s[8:9], s[4:5], 0x50                        // 000000002038: C0060202 00000050
	v_mbcnt_lo_u32_b32 v0, -1, 0                               // 000000002040: D28C0000 000100C1
	v_mbcnt_hi_u32_b32 v36, -1, v0                             // 000000002048: D28D0024 000200C1
	v_mov_b64_e32 v[0:1], 0                                    // 000000002050: 7E007080
	v_readfirstlane_b32 s2, v36                                // 000000002054: 7E040524
	s_nop 1                                                    // 000000002058: BF800001
	v_cmp_eq_u32_e64 s[2:3], s2, v36                           // 00000000205C: D0CA0002 00024802
	s_and_saveexec_b64 s[4:5], s[2:3]                          // 000000002064: BE842002
	s_cbranch_execz 66                                         // 000000002068: BF880042 <print+0x174>
	v_mov_b32_e32 v3, 0                                        // 00000000206C: 7E060280
	s_waitcnt lgkmcnt(0)                                       // 000000002070: BF8CC07F
	global_load_dwordx2 v[6:7], v3, s[8:9] offset:24 sc0 sc1   // 000000002074: DE558018 06080003
	s_waitcnt vmcnt(0)                                         // 00000000207C: BF8C0F70
	buffer_inv sc0 sc1                                         // 000000002080: E0A4C000 00000000
	global_load_dwordx2 v[0:1], v3, s[8:9] offset:40           // 000000002088: DC548028 00080003
	global_load_dwordx2 v[4:5], v3, s[8:9]                     // 000000002090: DC548000 04080003
	s_waitcnt vmcnt(1)                                         // 000000002098: BF8C0F71
	v_and_b32_e32 v0, v0, v6                                   // 00000000209C: 26000D00
	v_and_b32_e32 v1, v1, v7                                   // 0000000020A0: 26020F01
	v_mul_lo_u32 v1, v1, 24                                    // 0000000020A4: D2850001 00013101
	v_mul_hi_u32 v8, v0, 24                                    // 0000000020AC: D2860008 00013100
	v_add_u32_e32 v1, v8, v1                                   // 0000000020B4: 68020308
	v_mul_lo_u32 v0, v0, 24                                    // 0000000020B8: D2850000 00013100
	s_waitcnt vmcnt(0)                                         // 0000000020C0: BF8C0F70
	v_lshl_add_u64 v[0:1], v[4:5], 0, v[0:1]                   // 0000000020C4: D2080000 04010104
	global_load_dwordx2 v[4:5], v[0:1], off sc0 sc1            // 0000000020CC: DE558000 047F0000
	s_waitcnt vmcnt(0)                                         // 0000000020D4: BF8C0F70
	global_atomic_cmpswap_x2 v[0:1], v3, v[4:7], s[8:9] offset:24 sc0 sc1// 0000000020D8: DF858018 00080403
	s_waitcnt vmcnt(0)                                         // 0000000020E0: BF8C0F70
	buffer_inv sc0 sc1                                         // 0000000020E4: E0A4C000 00000000
	v_cmp_ne_u64_e32 vcc, v[0:1], v[6:7]                       // 0000000020EC: 7DDA0D00
	s_and_saveexec_b64 s[6:7], vcc                             // 0000000020F0: BE86206A
	s_cbranch_execz 30                                         // 0000000020F4: BF88001E <print+0x170>
	s_mov_b64 s[10:11], 0                                      // 0000000020F8: BE8A0180
	s_sleep 1                                                  // 0000000020FC: BF8E0001
	global_load_dwordx2 v[4:5], v3, s[8:9] offset:40           // 000000002100: DC548028 04080003
	global_load_dwordx2 v[8:9], v3, s[8:9]                     // 000000002108: DC548000 08080003
	v_mov_b64_e32 v[6:7], v[0:1]                               // 000000002110: 7E0C7100
	s_waitcnt vmcnt(1)                                         // 000000002114: BF8C0F71
	v_and_b32_e32 v0, v4, v6                                   // 000000002118: 26000D04
	s_waitcnt vmcnt(0)                                         // 00000000211C: BF8C0F70
	v_mad_u64_u32 v[0:1], s[12:13], v0, 24, v[8:9]             // 000000002120: D1E80C00 04213100
	v_and_b32_e32 v5, v5, v7                                   // 000000002128: 260A0F05
	v_mov_b32_e32 v4, v1                                       // 00000000212C: 7E080301
	v_mad_u64_u32 v[4:5], s[12:13], v5, 24, v[4:5]             // 000000002130: D1E80C04 04113105
	v_mov_b32_e32 v1, v4                                       // 000000002138: 7E020304
	global_load_dwordx2 v[4:5], v[0:1], off sc0 sc1            // 00000000213C: DE558000 047F0000
	s_waitcnt vmcnt(0)                                         // 000000002144: BF8C0F70
	global_atomic_cmpswap_x2 v[0:1], v3, v[4:7], s[8:9] offset:24 sc0 sc1// 000000002148: DF858018 00080403
	s_waitcnt vmcnt(0)                                         // 000000002150: BF8C0F70
	buffer_inv sc0 sc1                                         // 000000002154: E0A4C000 00000000
	v_cmp_eq_u64_e32 vcc, v[0:1], v[6:7]                       // 00000000215C: 7DD40D00
	s_or_b64 s[10:11], vcc, s[10:11]                           // 000000002160: 878A0A6A
	s_andn2_b64 exec, exec, s[10:11]                           // 000000002164: 89FE0A7E
	s_cbranch_execnz 65508                                     // 000000002168: BF89FFE4 <print+0xfc>
	s_or_b64 exec, exec, s[10:11]                              // 00000000216C: 87FE0A7E
	s_or_b64 exec, exec, s[6:7]                                // 000000002170: 87FE067E
	s_or_b64 exec, exec, s[4:5]                                // 000000002174: 87FE047E
	v_mov_b32_e32 v31, 0                                       // 000000002178: 7E3E0280
	s_waitcnt lgkmcnt(0)                                       // 00000000217C: BF8CC07F
	global_load_dwordx2 v[8:9], v31, s[8:9] offset:40          // 000000002180: DC548028 0808001F
	global_load_dwordx4 v[4:7], v31, s[8:9]                    // 000000002188: DC5C8000 0408001F
	v_readfirstlane_b32 s5, v1                                 // 000000002190: 7E0A0501
	v_readfirstlane_b32 s4, v0                                 // 000000002194: 7E080500
	s_mov_b64 s[6:7], exec                                     // 000000002198: BE86017E
	s_waitcnt vmcnt(1)                                         // 00000000219C: BF8C0F71
	v_readfirstlane_b32 s10, v8                                // 0000000021A0: 7E140508
	v_readfirstlane_b32 s11, v9                                // 0000000021A4: 7E160509
	s_and_b64 s[10:11], s[10:11], s[4:5]                       // 0000000021A8: 868A040A
	s_mul_i32 s12, s11, 24                                     // 0000000021AC: 920C980B
	s_mul_hi_u32 s13, s10, 24                                  // 0000000021B0: 960D980A
	s_add_i32 s13, s13, s12                                    // 0000000021B4: 810D0C0D
	s_mul_i32 s12, s10, 24                                     // 0000000021B8: 920C980A
	s_waitcnt vmcnt(0)                                         // 0000000021BC: BF8C0F70
	v_lshl_add_u64 v[0:1], v[4:5], 0, s[12:13]                 // 0000000021C0: D2080000 00310104
	s_and_saveexec_b64 s[12:13], s[2:3]                        // 0000000021C8: BE8C2002
	s_cbranch_execz 5                                          // 0000000021CC: BF880005 <print+0x1e4>
	v_mov_b64_e32 v[8:9], s[6:7]                               // 0000000021D0: 7E107006
	v_mov_b32_e32 v10, 2                                       // 0000000021D4: 7E140282
	v_mov_b32_e32 v11, 1                                       // 0000000021D8: 7E160281
	global_store_dwordx4 v[0:1], v[8:11], off offset:8         // 0000000021DC: DC7C8008 007F0800
	s_or_b64 exec, exec, s[12:13]                              // 0000000021E4: 87FE0C7E
	s_lshl_b64 s[6:7], s[10:11], 12                            // 0000000021E8: 8E868C0A
	v_lshl_add_u64 v[8:9], v[6:7], 0, s[6:7]                   // 0000000021EC: D2080008 00190106
	s_mov_b32 s12, 0                                           // 0000000021F4: BE8C0080
	v_lshlrev_b32_e32 v30, 6, v36                              // 0000000021F8: 243C4886
	v_mov_b32_e32 v10, 33                                      // 0000000021FC: 7E1402A1
	v_mov_b32_e32 v11, v31                                     // 000000002200: 7E16031F
	v_mov_b32_e32 v12, v31                                     // 000000002204: 7E18031F
	v_mov_b32_e32 v13, v31                                     // 000000002208: 7E1A031F
	v_readfirstlane_b32 s6, v8                                 // 00000000220C: 7E0C0508
	v_readfirstlane_b32 s7, v9                                 // 000000002210: 7E0E0509
	s_mov_b32 s13, s12                                         // 000000002214: BE8D000C
	s_mov_b32 s14, s12                                         // 000000002218: BE8E000C
	s_mov_b32 s15, s12                                         // 00000000221C: BE8F000C
	s_nop 1                                                    // 000000002220: BF800001
	global_store_dwordx4 v30, v[10:13], s[6:7]                 // 000000002224: DC7C8000 00060A1E
	s_nop 1                                                    // 00000000222C: BF800001
	v_mov_b64_e32 v[10:11], s[12:13]                           // 000000002230: 7E14700C
	v_mov_b64_e32 v[12:13], s[14:15]                           // 000000002234: 7E18700E
	global_store_dwordx4 v30, v[10:13], s[6:7] offset:16       // 000000002238: DC7C8010 00060A1E
	global_store_dwordx4 v30, v[10:13], s[6:7] offset:32       // 000000002240: DC7C8020 00060A1E
	global_store_dwordx4 v30, v[10:13], s[6:7] offset:48       // 000000002248: DC7C8030 00060A1E
	s_and_saveexec_b64 s[6:7], s[2:3]                          // 000000002250: BE862002
	s_cbranch_execz 85                                         // 000000002254: BF880055 <print+0x3ac>
	v_mov_b32_e32 v3, 0                                        // 000000002258: 7E060280
	global_load_dwordx2 v[14:15], v3, s[8:9] offset:32 sc0 sc1 // 00000000225C: DE558020 0E080003
	global_load_dwordx2 v[6:7], v3, s[8:9] offset:40           // 000000002264: DC548028 06080003
	v_mov_b32_e32 v12, s4                                      // 00000000226C: 7E180204
	v_mov_b32_e32 v13, s5                                      // 000000002270: 7E1A0205
	s_waitcnt vmcnt(0)                                         // 000000002274: BF8C0F70
	v_and_b32_e32 v6, s4, v6                                   // 000000002278: 260C0C04
	v_and_b32_e32 v7, s5, v7                                   // 00000000227C: 260E0E05
	v_mul_lo_u32 v7, v7, 24                                    // 000000002280: D2850007 00013107
	v_mul_hi_u32 v10, v6, 24                                   // 000000002288: D286000A 00013106
	v_mul_lo_u32 v6, v6, 24                                    // 000000002290: D2850006 00013106
	v_add_u32_e32 v7, v10, v7                                  // 000000002298: 680E0F0A
	v_lshl_add_u64 v[10:11], v[4:5], 0, v[6:7]                 // 00000000229C: D208000A 04190104
	global_store_dwordx2 v[10:11], v[14:15], off               // 0000000022A4: DC748000 007F0E0A
	buffer_wbl2 sc0 sc1                                        // 0000000022AC: E0A0C000 00000000
	s_waitcnt vmcnt(0)                                         // 0000000022B4: BF8C0F70
	global_atomic_cmpswap_x2 v[6:7], v3, v[12:15], s[8:9] offset:32 sc0 sc1// 0000000022B8: DF858020 06080C03
	s_waitcnt vmcnt(0)                                         // 0000000022C0: BF8C0F70
	v_cmp_ne_u64_e32 vcc, v[6:7], v[14:15]                     // 0000000022C4: 7DDA1D06
	s_and_saveexec_b64 s[10:11], vcc                           // 0000000022C8: BE8A206A
	s_cbranch_execz 17                                         // 0000000022CC: BF880011 <print+0x314>
	s_mov_b64 s[12:13], 0                                      // 0000000022D0: BE8C0180
	s_sleep 1                                                  // 0000000022D4: BF8E0001
	global_store_dwordx2 v[10:11], v[6:7], off                 // 0000000022D8: DC748000 007F060A
	v_mov_b32_e32 v4, s4                                       // 0000000022E0: 7E080204
	v_mov_b32_e32 v5, s5                                       // 0000000022E4: 7E0A0205
	buffer_wbl2 sc0 sc1                                        // 0000000022E8: E0A0C000 00000000
	s_waitcnt vmcnt(0)                                         // 0000000022F0: BF8C0F70
	global_atomic_cmpswap_x2 v[4:5], v3, v[4:7], s[8:9] offset:32 sc0 sc1// 0000000022F4: DF858020 04080403
	s_waitcnt vmcnt(0)                                         // 0000000022FC: BF8C0F70
	v_cmp_eq_u64_e32 vcc, v[4:5], v[6:7]                       // 000000002300: 7DD40D04
	s_or_b64 s[12:13], vcc, s[12:13]                           // 000000002304: 878C0C6A
	v_mov_b64_e32 v[6:7], v[4:5]                               // 000000002308: 7E0C7104
	s_andn2_b64 exec, exec, s[12:13]                           // 00000000230C: 89FE0C7E
	s_cbranch_execnz 65520                                     // 000000002310: BF89FFF0 <print+0x2d4>
	s_or_b64 exec, exec, s[10:11]                              // 000000002314: 87FE0A7E
	v_mov_b32_e32 v7, 0                                        // 000000002318: 7E0E0280
	global_load_dwordx2 v[4:5], v7, s[8:9] offset:16           // 00000000231C: DC548010 04080007
	s_mov_b64 s[10:11], exec                                   // 000000002324: BE8A017E
	v_mbcnt_lo_u32_b32 v3, s10, 0                              // 000000002328: D28C0003 0001000A
	v_mbcnt_hi_u32_b32 v3, s11, v3                             // 000000002330: D28D0003 0002060B
	v_cmp_eq_u32_e32 vcc, 0, v3                                // 000000002338: 7D940680
	s_and_saveexec_b64 s[12:13], vcc                           // 00000000233C: BE8C206A
	s_cbranch_execz 7                                          // 000000002340: BF880007 <print+0x360>
	s_bcnt1_i32_b64 s10, s[10:11]                              // 000000002344: BE8A0D0A
	v_mov_b32_e32 v6, s10                                      // 000000002348: 7E0C020A
	buffer_wbl2 sc0 sc1                                        // 00000000234C: E0A0C000 00000000
	s_waitcnt vmcnt(0)                                         // 000000002354: BF8C0F70
	global_atomic_add_x2 v[4:5], v[6:7], off offset:8 sc1      // 000000002358: DF888008 007F0604
	s_or_b64 exec, exec, s[12:13]                              // 000000002360: 87FE0C7E
	s_waitcnt vmcnt(0)                                         // 000000002364: BF8C0F70
	global_load_dwordx2 v[6:7], v[4:5], off offset:16          // 000000002368: DC548010 067F0004
	s_waitcnt vmcnt(0)                                         // 000000002370: BF8C0F70
	v_cmp_eq_u64_e32 vcc, 0, v[6:7]                            // 000000002374: 7DD40C80
	s_cbranch_vccnz 12                                         // 000000002378: BF87000C <print+0x3ac>
	global_load_dword v4, v[4:5], off offset:24                // 00000000237C: DC508018 047F0004
	v_mov_b32_e32 v5, 0                                        // 000000002384: 7E0A0280
	s_waitcnt vmcnt(0)                                         // 000000002388: BF8C0F70
	v_readfirstlane_b32 s10, v4                                // 00000000238C: 7E140504
	s_and_b32 m0, s10, 0xffffff                                // 000000002390: 867CFF0A 00FFFFFF
	buffer_wbl2 sc0 sc1                                        // 000000002398: E0A0C000 00000000
	global_store_dwordx2 v[6:7], v[4:5], off sc0 sc1           // 0000000023A0: DE758000 007F0406
	s_sendmsg sendmsg(MSG_INTERRUPT)                           // 0000000023A8: BF900001
	s_or_b64 exec, exec, s[6:7]                                // 0000000023AC: 87FE067E
	v_lshl_add_u64 v[4:5], v[8:9], 0, v[30:31]                 // 0000000023B0: D2080004 04790108
	s_branch 8                                                 // 0000000023B8: BF820008 <print+0x3dc>
	s_or_b64 exec, exec, s[6:7]                                // 0000000023BC: 87FE067E
	v_readfirstlane_b32 s6, v3                                 // 0000000023C0: 7E0C0503
	s_cmp_eq_u32 s6, 0                                         // 0000000023C4: BF068006
	s_cbranch_scc1 3                                           // 0000000023C8: BF850003 <print+0x3d8>
	s_sleep 1                                                  // 0000000023CC: BF8E0001
	s_cbranch_execnz 2                                         // 0000000023D0: BF890002 <print+0x3dc>
	s_branch 11                                                // 0000000023D4: BF82000B <print+0x404>
	s_branch 10                                                // 0000000023D8: BF82000A <print+0x404>
	v_mov_b32_e32 v3, 1                                        // 0000000023DC: 7E060281
	s_and_saveexec_b64 s[6:7], s[2:3]                          // 0000000023E0: BE862002
	s_cbranch_execz 65525                                      // 0000000023E4: BF88FFF5 <print+0x3bc>
	global_load_dword v3, v[0:1], off offset:20 sc0 sc1        // 0000000023E8: DE518014 037F0000
	s_waitcnt vmcnt(0)                                         // 0000000023F0: BF8C0F70
	buffer_inv sc0 sc1                                         // 0000000023F4: E0A4C000 00000000
	v_and_b32_e32 v3, 1, v3                                    // 0000000023FC: 26060681
	s_branch 65518                                             // 000000002400: BF82FFEE <print+0x3bc>
	global_load_dwordx2 v[4:5], v[4:5], off                    // 000000002404: DC548000 047F0004
	s_and_saveexec_b64 s[6:7], s[2:3]                          // 00000000240C: BE862002
	s_cbranch_execz 55                                         // 000000002410: BF880037 <print+0x4f0>
	v_mov_b32_e32 v3, 0                                        // 000000002414: 7E060280
	global_load_dwordx2 v[0:1], v3, s[8:9] offset:40           // 000000002418: DC548028 00080003
	global_load_dwordx2 v[10:11], v3, s[8:9] offset:24 sc0 sc1 // 000000002420: DE558018 0A080003
	global_load_dwordx2 v[6:7], v3, s[8:9]                     // 000000002428: DC548000 06080003
	s_waitcnt vmcnt(2)                                         // 000000002430: BF8C0F72
	v_readfirstlane_b32 s10, v0                                // 000000002434: 7E140500
	v_readfirstlane_b32 s11, v1                                // 000000002438: 7E160501
	s_add_u32 s12, s10, 1                                      // 00000000243C: 800C810A
	s_addc_u32 s13, s11, 0                                     // 000000002440: 820D800B
	s_add_u32 s2, s12, s4                                      // 000000002444: 8002040C
	s_addc_u32 s3, s13, s5                                     // 000000002448: 8203050D
	s_cmp_eq_u64 s[2:3], 0                                     // 00000000244C: BF128002
	s_cselect_b32 s3, s13, s3                                  // 000000002450: 8503030D
	s_cselect_b32 s2, s12, s2                                  // 000000002454: 8502020C
	s_and_b64 s[4:5], s[2:3], s[10:11]                         // 000000002458: 86840A02
	s_mul_i32 s5, s5, 24                                       // 00000000245C: 92059805
	s_mul_hi_u32 s10, s4, 24                                   // 000000002460: 960A9804
	s_mul_i32 s4, s4, 24                                       // 000000002464: 92049804
	s_add_i32 s5, s10, s5                                      // 000000002468: 8105050A
	s_waitcnt vmcnt(0)                                         // 00000000246C: BF8C0F70
	v_lshl_add_u64 v[0:1], v[6:7], 0, s[4:5]                   // 000000002470: D2080000 00110106
	v_mov_b32_e32 v8, s2                                       // 000000002478: 7E100202
	global_store_dwordx2 v[0:1], v[10:11], off                 // 00000000247C: DC748000 007F0A00
	v_mov_b32_e32 v9, s3                                       // 000000002484: 7E120203
	buffer_wbl2 sc0 sc1                                        // 000000002488: E0A0C000 00000000
	s_waitcnt vmcnt(0)                                         // 000000002490: BF8C0F70
	global_atomic_cmpswap_x2 v[8:9], v3, v[8:11], s[8:9] offset:24 sc0 sc1// 000000002494: DF858018 08080803
	s_mov_b64 s[4:5], 0                                        // 00000000249C: BE840180
	s_waitcnt vmcnt(0)                                         // 0000000024A0: BF8C0F70
	v_cmp_ne_u64_e32 vcc, v[8:9], v[10:11]                     // 0000000024A4: 7DDA1508
	s_and_b64 exec, exec, vcc                                  // 0000000024A8: 86FE6A7E
	s_cbranch_execz 16                                         // 0000000024AC: BF880010 <print+0x4f0>
	s_sleep 1                                                  // 0000000024B0: BF8E0001
	global_store_dwordx2 v[0:1], v[8:9], off                   // 0000000024B4: DC748000 007F0800
	v_mov_b32_e32 v6, s2                                       // 0000000024BC: 7E0C0202
	v_mov_b32_e32 v7, s3                                       // 0000000024C0: 7E0E0203
	buffer_wbl2 sc0 sc1                                        // 0000000024C4: E0A0C000 00000000
	s_waitcnt vmcnt(0)                                         // 0000000024CC: BF8C0F70
	global_atomic_cmpswap_x2 v[6:7], v3, v[6:9], s[8:9] offset:24 sc0 sc1// 0000000024D0: DF858018 06080603
	s_waitcnt vmcnt(0)                                         // 0000000024D8: BF8C0F70
	v_cmp_eq_u64_e32 vcc, v[6:7], v[8:9]                       // 0000000024DC: 7DD41106
	s_or_b64 s[4:5], vcc, s[4:5]                               // 0000000024E0: 8784046A
	v_mov_b64_e32 v[8:9], v[6:7]                               // 0000000024E4: 7E107106
	s_andn2_b64 exec, exec, s[4:5]                             // 0000000024E8: 89FE047E
	s_cbranch_execnz 65520                                     // 0000000024EC: BF89FFF0 <print+0x4b0>
	s_or_b64 exec, exec, s[6:7]                                // 0000000024F0: 87FE067E
	s_getpc_b64 s[4:5]                                         // 0000000024F4: BE841C00
	s_add_u32 s4, s4, 0xffffeac8                               // 0000000024F8: 8004FF04 FFFFEAC8
	s_addc_u32 s5, s5, -1                                      // 000000002500: 8205FF05 FFFFFFFF
	s_cmp_lg_u64 s[4:5], 0                                     // 000000002508: BF138004
	s_cbranch_scc0 553                                         // 00000000250C: BF840229 <print+0xdb4>
	s_waitcnt vmcnt(0)                                         // 000000002510: BF8C0F70
	v_and_b32_e32 v0, 2, v4                                    // 000000002514: 26000882
	v_mov_b32_e32 v33, 0                                       // 000000002518: 7E420280
	v_and_b32_e32 v6, -3, v4                                   // 00000000251C: 260C08C3
	v_mov_b32_e32 v7, v5                                       // 000000002520: 7E0E0305
	s_mov_b64 s[6:7], 53                                       // 000000002524: BE8601B5
	v_mov_b32_e32 v12, 2                                       // 000000002528: 7E180282
	v_mov_b32_e32 v13, 1                                       // 00000000252C: 7E1A0281
	s_branch 7                                                 // 000000002530: BF820007 <print+0x550>
	s_or_b64 exec, exec, s[14:15]                              // 000000002534: 87FE0E7E
	s_sub_u32 s6, s6, s10                                      // 000000002538: 80860A06
	s_subb_u32 s7, s7, s11                                     // 00000000253C: 82870B07
	s_add_u32 s4, s4, s10                                      // 000000002540: 80040A04
	s_addc_u32 s5, s5, s11                                     // 000000002544: 82050B05
	s_cmp_lg_u64 s[6:7], 0                                     // 000000002548: BF138006
	s_cbranch_scc0 536                                         // 00000000254C: BF840218 <print+0xdb0>
	v_cmp_lt_u64_e64 s[2:3], s[6:7], 56                        // 000000002550: D0E90002 00017006
	s_and_b64 s[2:3], s[2:3], exec                             // 000000002558: 86827E02
	s_cselect_b32 s11, s7, 0                                   // 00000000255C: 850B8007
	s_cselect_b32 s10, s6, 56                                  // 000000002560: 850AB806
	v_cmp_gt_u64_e64 s[12:13], s[6:7], 7                       // 000000002564: D0EC000C 00010E06
	s_add_u32 s2, s4, 8                                        // 00000000256C: 80028804
	s_addc_u32 s3, s5, 0                                       // 000000002570: 82038005
	s_and_b64 vcc, exec, s[12:13]                              // 000000002574: 86EA0C7E
	s_cbranch_vccnz 22                                         // 000000002578: BF870016 <print+0x5d4>
	s_cmp_eq_u64 s[6:7], 0                                     // 00000000257C: BF128006
	s_cbranch_scc1 22                                          // 000000002580: BF850016 <print+0x5dc>
	s_lshl_b64 s[2:3], s[10:11], 3                             // 000000002584: 8E82830A
	s_mov_b64 s[12:13], 0                                      // 000000002588: BE8C0180
	v_mov_b64_e32 v[8:9], 0                                    // 00000000258C: 7E107080
	s_mov_b64 s[14:15], s[4:5]                                 // 000000002590: BE8E0104
	global_load_ubyte v1, v33, s[14:15]                        // 000000002594: DC408000 010E0021
	s_waitcnt vmcnt(0)                                         // 00000000259C: BF8C0F70
	v_and_b32_e32 v32, 0xffff, v1                              // 0000000025A0: 264002FF 0000FFFF
	v_lshlrev_b64 v[10:11], s12, v[32:33]                      // 0000000025A8: D28F000A 0002400C
	s_add_u32 s12, s12, 8                                      // 0000000025B0: 800C880C
	s_addc_u32 s13, s13, 0                                     // 0000000025B4: 820D800D
	s_add_u32 s14, s14, 1                                      // 0000000025B8: 800E810E
	s_addc_u32 s15, s15, 0                                     // 0000000025BC: 820F800F
	v_or_b32_e32 v8, v10, v8                                   // 0000000025C0: 2810110A
	s_cmp_lg_u32 s2, s12                                       // 0000000025C4: BF070C02
	v_or_b32_e32 v9, v11, v9                                   // 0000000025C8: 2812130B
	s_cbranch_scc1 65521                                       // 0000000025CC: BF85FFF1 <print+0x594>
	s_branch 3                                                 // 0000000025D0: BF820003 <print+0x5e0>
	s_mov_b32 s16, 0                                           // 0000000025D4: BE900080
	s_branch 4                                                 // 0000000025D8: BF820004 <print+0x5ec>
	v_mov_b64_e32 v[8:9], 0                                    // 0000000025DC: 7E107080
	s_mov_b64 s[2:3], s[4:5]                                   // 0000000025E0: BE820104
	s_mov_b32 s16, 0                                           // 0000000025E4: BE900080
	s_cbranch_execnz 3                                         // 0000000025E8: BF890003 <print+0x5f8>
	global_load_dwordx2 v[8:9], v33, s[4:5]                    // 0000000025EC: DC548000 08040021
	s_add_i32 s16, s10, -8                                     // 0000000025F4: 8110C80A
	s_add_u32 s12, s2, 8                                       // 0000000025F8: 800C8802
	s_addc_u32 s13, s3, 0                                      // 0000000025FC: 820D8003
	s_cmp_gt_u32 s16, 7                                        // 000000002600: BF088710
	s_cbranch_scc1 23                                          // 000000002604: BF850017 <print+0x664>
	s_cmp_eq_u32 s16, 0                                        // 000000002608: BF068010
	s_cbranch_scc1 23                                          // 00000000260C: BF850017 <print+0x66c>
	s_mov_b64 s[12:13], 0                                      // 000000002610: BE8C0180
	v_mov_b64_e32 v[14:15], 0                                  // 000000002614: 7E1C7080
	s_mov_b64 s[14:15], 0                                      // 000000002618: BE8E0180
	s_add_u32 s18, s2, s14                                     // 00000000261C: 80120E02
	s_addc_u32 s19, s3, s15                                    // 000000002620: 82130F03
	global_load_ubyte v1, v33, s[18:19]                        // 000000002624: DC408000 01120021
	s_add_u32 s14, s14, 1                                      // 00000000262C: 800E810E
	s_addc_u32 s15, s15, 0                                     // 000000002630: 820F800F
	s_waitcnt vmcnt(0)                                         // 000000002634: BF8C0F70
	v_and_b32_e32 v32, 0xffff, v1                              // 000000002638: 264002FF 0000FFFF
	v_lshlrev_b64 v[10:11], s12, v[32:33]                      // 000000002640: D28F000A 0002400C
	s_add_u32 s12, s12, 8                                      // 000000002648: 800C880C
	s_addc_u32 s13, s13, 0                                     // 00000000264C: 820D800D
	v_or_b32_e32 v14, v10, v14                                 // 000000002650: 281C1D0A
	s_cmp_lg_u32 s16, s14                                      // 000000002654: BF070E10
	v_or_b32_e32 v15, v11, v15                                 // 000000002658: 281E1F0B
	s_cbranch_scc1 65519                                       // 00000000265C: BF85FFEF <print+0x61c>
	s_branch 3                                                 // 000000002660: BF820003 <print+0x670>
	s_mov_b32 s17, 0                                           // 000000002664: BE910080
	s_branch 4                                                 // 000000002668: BF820004 <print+0x67c>
	v_mov_b64_e32 v[14:15], 0                                  // 00000000266C: 7E1C7080
	s_mov_b64 s[12:13], s[2:3]                                 // 000000002670: BE8C0102
	s_mov_b32 s17, 0                                           // 000000002674: BE910080
	s_cbranch_execnz 3                                         // 000000002678: BF890003 <print+0x688>
	global_load_dwordx2 v[14:15], v33, s[2:3]                  // 00000000267C: DC548000 0E020021
	s_add_i32 s17, s16, -8                                     // 000000002684: 8111C810
	s_add_u32 s2, s12, 8                                       // 000000002688: 8002880C
	s_addc_u32 s3, s13, 0                                      // 00000000268C: 8203800D
	s_cmp_gt_u32 s17, 7                                        // 000000002690: BF088711
	s_cbranch_scc1 23                                          // 000000002694: BF850017 <print+0x6f4>
	s_cmp_eq_u32 s17, 0                                        // 000000002698: BF068011
	s_cbranch_scc1 23                                          // 00000000269C: BF850017 <print+0x6fc>
	s_mov_b64 s[2:3], 0                                        // 0000000026A0: BE820180
	v_mov_b64_e32 v[16:17], 0                                  // 0000000026A4: 7E207080
	s_mov_b64 s[14:15], 0                                      // 0000000026A8: BE8E0180
	s_add_u32 s18, s12, s14                                    // 0000000026AC: 80120E0C
	s_addc_u32 s19, s13, s15                                   // 0000000026B0: 82130F0D
	global_load_ubyte v1, v33, s[18:19]                        // 0000000026B4: DC408000 01120021
	s_add_u32 s14, s14, 1                                      // 0000000026BC: 800E810E
	s_addc_u32 s15, s15, 0                                     // 0000000026C0: 820F800F
	s_waitcnt vmcnt(0)                                         // 0000000026C4: BF8C0F70
	v_and_b32_e32 v32, 0xffff, v1                              // 0000000026C8: 264002FF 0000FFFF
	v_lshlrev_b64 v[10:11], s2, v[32:33]                       // 0000000026D0: D28F000A 00024002
	s_add_u32 s2, s2, 8                                        // 0000000026D8: 80028802
	s_addc_u32 s3, s3, 0                                       // 0000000026DC: 82038003
	v_or_b32_e32 v16, v10, v16                                 // 0000000026E0: 2820210A
	s_cmp_lg_u32 s17, s14                                      // 0000000026E4: BF070E11
	v_or_b32_e32 v17, v11, v17                                 // 0000000026E8: 2822230B
	s_cbranch_scc1 65519                                       // 0000000026EC: BF85FFEF <print+0x6ac>
	s_branch 3                                                 // 0000000026F0: BF820003 <print+0x700>
	s_mov_b32 s16, 0                                           // 0000000026F4: BE900080
	s_branch 4                                                 // 0000000026F8: BF820004 <print+0x70c>
	v_mov_b64_e32 v[16:17], 0                                  // 0000000026FC: 7E207080
	s_mov_b64 s[2:3], s[12:13]                                 // 000000002700: BE82010C
	s_mov_b32 s16, 0                                           // 000000002704: BE900080
	s_cbranch_execnz 3                                         // 000000002708: BF890003 <print+0x718>
	global_load_dwordx2 v[16:17], v33, s[12:13]                // 00000000270C: DC548000 100C0021
	s_add_i32 s16, s17, -8                                     // 000000002714: 8110C811
	s_add_u32 s12, s2, 8                                       // 000000002718: 800C8802
	s_addc_u32 s13, s3, 0                                      // 00000000271C: 820D8003
	s_cmp_gt_u32 s16, 7                                        // 000000002720: BF088710
	s_cbranch_scc1 23                                          // 000000002724: BF850017 <print+0x784>
	s_cmp_eq_u32 s16, 0                                        // 000000002728: BF068010
	s_cbranch_scc1 23                                          // 00000000272C: BF850017 <print+0x78c>
	s_mov_b64 s[12:13], 0                                      // 000000002730: BE8C0180
	v_mov_b64_e32 v[18:19], 0                                  // 000000002734: 7E247080
	s_mov_b64 s[14:15], 0                                      // 000000002738: BE8E0180
	s_add_u32 s18, s2, s14                                     // 00000000273C: 80120E02
	s_addc_u32 s19, s3, s15                                    // 000000002740: 82130F03
	global_load_ubyte v1, v33, s[18:19]                        // 000000002744: DC408000 01120021
	s_add_u32 s14, s14, 1                                      // 00000000274C: 800E810E
	s_addc_u32 s15, s15, 0                                     // 000000002750: 820F800F
	s_waitcnt vmcnt(0)                                         // 000000002754: BF8C0F70
	v_and_b32_e32 v32, 0xffff, v1                              // 000000002758: 264002FF 0000FFFF
	v_lshlrev_b64 v[10:11], s12, v[32:33]                      // 000000002760: D28F000A 0002400C
	s_add_u32 s12, s12, 8                                      // 000000002768: 800C880C
	s_addc_u32 s13, s13, 0                                     // 00000000276C: 820D800D
	v_or_b32_e32 v18, v10, v18                                 // 000000002770: 2824250A
	s_cmp_lg_u32 s16, s14                                      // 000000002774: BF070E10
	v_or_b32_e32 v19, v11, v19                                 // 000000002778: 2826270B
	s_cbranch_scc1 65519                                       // 00000000277C: BF85FFEF <print+0x73c>
	s_branch 3                                                 // 000000002780: BF820003 <print+0x790>
	s_mov_b32 s17, 0                                           // 000000002784: BE910080
	s_branch 4                                                 // 000000002788: BF820004 <print+0x79c>
	v_mov_b64_e32 v[18:19], 0                                  // 00000000278C: 7E247080
	s_mov_b64 s[12:13], s[2:3]                                 // 000000002790: BE8C0102
	s_mov_b32 s17, 0                                           // 000000002794: BE910080
	s_cbranch_execnz 3                                         // 000000002798: BF890003 <print+0x7a8>
	global_load_dwordx2 v[18:19], v33, s[2:3]                  // 00000000279C: DC548000 12020021
	s_add_i32 s17, s16, -8                                     // 0000000027A4: 8111C810
	s_add_u32 s2, s12, 8                                       // 0000000027A8: 8002880C
	s_addc_u32 s3, s13, 0                                      // 0000000027AC: 8203800D
	s_cmp_gt_u32 s17, 7                                        // 0000000027B0: BF088711
	s_cbranch_scc1 23                                          // 0000000027B4: BF850017 <print+0x814>
	s_cmp_eq_u32 s17, 0                                        // 0000000027B8: BF068011
	s_cbranch_scc1 23                                          // 0000000027BC: BF850017 <print+0x81c>
	s_mov_b64 s[2:3], 0                                        // 0000000027C0: BE820180
	v_mov_b64_e32 v[20:21], 0                                  // 0000000027C4: 7E287080
	s_mov_b64 s[14:15], 0                                      // 0000000027C8: BE8E0180
	s_add_u32 s18, s12, s14                                    // 0000000027CC: 80120E0C
	s_addc_u32 s19, s13, s15                                   // 0000000027D0: 82130F0D
	global_load_ubyte v1, v33, s[18:19]                        // 0000000027D4: DC408000 01120021
	s_add_u32 s14, s14, 1                                      // 0000000027DC: 800E810E
	s_addc_u32 s15, s15, 0                                     // 0000000027E0: 820F800F
	s_waitcnt vmcnt(0)                                         // 0000000027E4: BF8C0F70
	v_and_b32_e32 v32, 0xffff, v1                              // 0000000027E8: 264002FF 0000FFFF
	v_lshlrev_b64 v[10:11], s2, v[32:33]                       // 0000000027F0: D28F000A 00024002
	s_add_u32 s2, s2, 8                                        // 0000000027F8: 80028802
	s_addc_u32 s3, s3, 0                                       // 0000000027FC: 82038003
	v_or_b32_e32 v20, v10, v20                                 // 000000002800: 2828290A
	s_cmp_lg_u32 s17, s14                                      // 000000002804: BF070E11
	v_or_b32_e32 v21, v11, v21                                 // 000000002808: 282A2B0B
	s_cbranch_scc1 65519                                       // 00000000280C: BF85FFEF <print+0x7cc>
	s_branch 3                                                 // 000000002810: BF820003 <print+0x820>
	s_mov_b32 s16, 0                                           // 000000002814: BE900080
	s_branch 4                                                 // 000000002818: BF820004 <print+0x82c>
	v_mov_b64_e32 v[20:21], 0                                  // 00000000281C: 7E287080
	s_mov_b64 s[2:3], s[12:13]                                 // 000000002820: BE82010C
	s_mov_b32 s16, 0                                           // 000000002824: BE900080
	s_cbranch_execnz 3                                         // 000000002828: BF890003 <print+0x838>
	global_load_dwordx2 v[20:21], v33, s[12:13]                // 00000000282C: DC548000 140C0021
	s_add_i32 s16, s17, -8                                     // 000000002834: 8110C811
	s_add_u32 s12, s2, 8                                       // 000000002838: 800C8802
	s_addc_u32 s13, s3, 0                                      // 00000000283C: 820D8003
	s_cmp_gt_u32 s16, 7                                        // 000000002840: BF088710
	s_cbranch_scc1 23                                          // 000000002844: BF850017 <print+0x8a4>
	s_cmp_eq_u32 s16, 0                                        // 000000002848: BF068010
	s_cbranch_scc1 23                                          // 00000000284C: BF850017 <print+0x8ac>
	s_mov_b64 s[12:13], 0                                      // 000000002850: BE8C0180
	v_mov_b64_e32 v[22:23], 0                                  // 000000002854: 7E2C7080
	s_mov_b64 s[14:15], 0                                      // 000000002858: BE8E0180
	s_add_u32 s18, s2, s14                                     // 00000000285C: 80120E02
	s_addc_u32 s19, s3, s15                                    // 000000002860: 82130F03
	global_load_ubyte v1, v33, s[18:19]                        // 000000002864: DC408000 01120021
	s_add_u32 s14, s14, 1                                      // 00000000286C: 800E810E
	s_addc_u32 s15, s15, 0                                     // 000000002870: 820F800F
	s_waitcnt vmcnt(0)                                         // 000000002874: BF8C0F70
	v_and_b32_e32 v32, 0xffff, v1                              // 000000002878: 264002FF 0000FFFF
	v_lshlrev_b64 v[10:11], s12, v[32:33]                      // 000000002880: D28F000A 0002400C
	s_add_u32 s12, s12, 8                                      // 000000002888: 800C880C
	s_addc_u32 s13, s13, 0                                     // 00000000288C: 820D800D
	v_or_b32_e32 v22, v10, v22                                 // 000000002890: 282C2D0A
	s_cmp_lg_u32 s16, s14                                      // 000000002894: BF070E10
	v_or_b32_e32 v23, v11, v23                                 // 000000002898: 282E2F0B
	s_cbranch_scc1 65519                                       // 00000000289C: BF85FFEF <print+0x85c>
	s_branch 3                                                 // 0000000028A0: BF820003 <print+0x8b0>
	s_mov_b32 s17, 0                                           // 0000000028A4: BE910080
	s_branch 4                                                 // 0000000028A8: BF820004 <print+0x8bc>
	v_mov_b64_e32 v[22:23], 0                                  // 0000000028AC: 7E2C7080
	s_mov_b64 s[12:13], s[2:3]                                 // 0000000028B0: BE8C0102
	s_mov_b32 s17, 0                                           // 0000000028B4: BE910080
	s_cbranch_execnz 3                                         // 0000000028B8: BF890003 <print+0x8c8>
	global_load_dwordx2 v[22:23], v33, s[2:3]                  // 0000000028BC: DC548000 16020021
	s_add_i32 s17, s16, -8                                     // 0000000028C4: 8111C810
	s_cmp_gt_u32 s17, 7                                        // 0000000028C8: BF088711
	s_cbranch_scc1 22                                          // 0000000028CC: BF850016 <print+0x928>
	s_cmp_eq_u32 s17, 0                                        // 0000000028D0: BF068011
	s_cbranch_scc1 21                                          // 0000000028D4: BF850015 <print+0x92c>
	s_mov_b64 s[2:3], 0                                        // 0000000028D8: BE820180
	v_mov_b64_e32 v[24:25], 0                                  // 0000000028DC: 7E307080
	s_mov_b64 s[14:15], s[12:13]                               // 0000000028E0: BE8E010C
	global_load_ubyte v1, v33, s[14:15]                        // 0000000028E4: DC408000 010E0021
	s_add_i32 s17, s17, -1                                     // 0000000028EC: 8111C111
	s_waitcnt vmcnt(0)                                         // 0000000028F0: BF8C0F70
	v_and_b32_e32 v32, 0xffff, v1                              // 0000000028F4: 264002FF 0000FFFF
	v_lshlrev_b64 v[10:11], s2, v[32:33]                       // 0000000028FC: D28F000A 00024002
	s_add_u32 s2, s2, 8                                        // 000000002904: 80028802
	s_addc_u32 s3, s3, 0                                       // 000000002908: 82038003
	s_add_u32 s14, s14, 1                                      // 00000000290C: 800E810E
	s_addc_u32 s15, s15, 0                                     // 000000002910: 820F800F
	v_or_b32_e32 v24, v10, v24                                 // 000000002914: 2830310A
	s_cmp_lg_u32 s17, 0                                        // 000000002918: BF078011
	v_or_b32_e32 v25, v11, v25                                 // 00000000291C: 2832330B
	s_cbranch_scc1 65520                                       // 000000002920: BF85FFF0 <print+0x8e4>
	s_branch 2                                                 // 000000002924: BF820002 <print+0x930>
	s_branch 2                                                 // 000000002928: BF820002 <print+0x934>
	v_mov_b64_e32 v[24:25], 0                                  // 00000000292C: 7E307080
	s_cbranch_execnz 2                                         // 000000002930: BF890002 <print+0x93c>
	global_load_dwordx2 v[24:25], v33, s[12:13]                // 000000002934: DC548000 180C0021
	v_readfirstlane_b32 s2, v36                                // 00000000293C: 7E040524
	v_mov_b64_e32 v[10:11], 0                                  // 000000002940: 7E147080
	s_nop 0                                                    // 000000002944: BF800000
	v_cmp_eq_u32_e64 s[2:3], s2, v36                           // 000000002948: D0CA0002 00024802
	s_and_saveexec_b64 s[12:13], s[2:3]                        // 000000002950: BE8C2002
	s_cbranch_execz 64                                         // 000000002954: BF880040 <print+0xa58>
	global_load_dwordx2 v[28:29], v33, s[8:9] offset:24 sc0 sc1// 000000002958: DE558018 1C080021
	s_waitcnt vmcnt(0)                                         // 000000002960: BF8C0F70
	buffer_inv sc0 sc1                                         // 000000002964: E0A4C000 00000000
	global_load_dwordx2 v[10:11], v33, s[8:9] offset:40        // 00000000296C: DC548028 0A080021
	global_load_dwordx2 v[26:27], v33, s[8:9]                  // 000000002974: DC548000 1A080021
	s_waitcnt vmcnt(1)                                         // 00000000297C: BF8C0F71
	v_and_b32_e32 v1, v10, v28                                 // 000000002980: 2602390A
	v_and_b32_e32 v3, v11, v29                                 // 000000002984: 26063B0B
	v_mul_lo_u32 v3, v3, 24                                    // 000000002988: D2850003 00013103
	v_mul_hi_u32 v10, v1, 24                                   // 000000002990: D286000A 00013101
	v_add_u32_e32 v11, v10, v3                                 // 000000002998: 6816070A
	v_mul_lo_u32 v10, v1, 24                                   // 00000000299C: D285000A 00013101
	s_waitcnt vmcnt(0)                                         // 0000000029A4: BF8C0F70
	v_lshl_add_u64 v[10:11], v[26:27], 0, v[10:11]             // 0000000029A8: D208000A 0429011A
	global_load_dwordx2 v[26:27], v[10:11], off sc0 sc1        // 0000000029B0: DE558000 1A7F000A
	s_waitcnt vmcnt(0)                                         // 0000000029B8: BF8C0F70
	global_atomic_cmpswap_x2 v[10:11], v33, v[26:29], s[8:9] offset:24 sc0 sc1// 0000000029BC: DF858018 0A081A21
	s_waitcnt vmcnt(0)                                         // 0000000029C4: BF8C0F70
	buffer_inv sc0 sc1                                         // 0000000029C8: E0A4C000 00000000
	v_cmp_ne_u64_e32 vcc, v[10:11], v[28:29]                   // 0000000029D0: 7DDA390A
	s_and_saveexec_b64 s[14:15], vcc                           // 0000000029D4: BE8E206A
	s_cbranch_execz 30                                         // 0000000029D8: BF88001E <print+0xa54>
	s_mov_b64 s[16:17], 0                                      // 0000000029DC: BE900180
	s_sleep 1                                                  // 0000000029E0: BF8E0001
	global_load_dwordx2 v[26:27], v33, s[8:9] offset:40        // 0000000029E4: DC548028 1A080021
	global_load_dwordx2 v[34:35], v33, s[8:9]                  // 0000000029EC: DC548000 22080021
	v_mov_b64_e32 v[28:29], v[10:11]                           // 0000000029F4: 7E38710A
	s_waitcnt vmcnt(1)                                         // 0000000029F8: BF8C0F71
	v_and_b32_e32 v3, v26, v28                                 // 0000000029FC: 2606391A
	s_waitcnt vmcnt(0)                                         // 000000002A00: BF8C0F70
	v_mad_u64_u32 v[10:11], s[18:19], v3, 24, v[34:35]         // 000000002A04: D1E8120A 04893103
	v_and_b32_e32 v1, v27, v29                                 // 000000002A0C: 26023B1B
	v_mov_b32_e32 v26, v11                                     // 000000002A10: 7E34030B
	v_mad_u64_u32 v[26:27], s[18:19], v1, 24, v[26:27]         // 000000002A14: D1E8121A 04693101
	v_mov_b32_e32 v11, v26                                     // 000000002A1C: 7E16031A
	global_load_dwordx2 v[26:27], v[10:11], off sc0 sc1        // 000000002A20: DE558000 1A7F000A
	s_waitcnt vmcnt(0)                                         // 000000002A28: BF8C0F70
	global_atomic_cmpswap_x2 v[10:11], v33, v[26:29], s[8:9] offset:24 sc0 sc1// 000000002A2C: DF858018 0A081A21
	s_waitcnt vmcnt(0)                                         // 000000002A34: BF8C0F70
	buffer_inv sc0 sc1                                         // 000000002A38: E0A4C000 00000000
	v_cmp_eq_u64_e32 vcc, v[10:11], v[28:29]                   // 000000002A40: 7DD4390A
	s_or_b64 s[16:17], vcc, s[16:17]                           // 000000002A44: 8790106A
	s_andn2_b64 exec, exec, s[16:17]                           // 000000002A48: 89FE107E
	s_cbranch_execnz 65508                                     // 000000002A4C: BF89FFE4 <print+0x9e0>
	s_or_b64 exec, exec, s[16:17]                              // 000000002A50: 87FE107E
	s_or_b64 exec, exec, s[14:15]                              // 000000002A54: 87FE0E7E
	s_or_b64 exec, exec, s[12:13]                              // 000000002A58: 87FE0C7E
	global_load_dwordx2 v[34:35], v33, s[8:9] offset:40        // 000000002A5C: DC548028 22080021
	global_load_dwordx4 v[26:29], v33, s[8:9]                  // 000000002A64: DC5C8000 1A080021
	v_readfirstlane_b32 s13, v11                               // 000000002A6C: 7E1A050B
	v_readfirstlane_b32 s12, v10                               // 000000002A70: 7E18050A
	s_mov_b64 s[14:15], exec                                   // 000000002A74: BE8E017E
	s_waitcnt vmcnt(1)                                         // 000000002A78: BF8C0F71
	v_readfirstlane_b32 s16, v34                               // 000000002A7C: 7E200522
	v_readfirstlane_b32 s17, v35                               // 000000002A80: 7E220523
	s_and_b64 s[16:17], s[16:17], s[12:13]                     // 000000002A84: 86900C10
	s_mul_i32 s18, s17, 24                                     // 000000002A88: 92129811
	s_mul_hi_u32 s19, s16, 24                                  // 000000002A8C: 96139810
	s_add_i32 s19, s19, s18                                    // 000000002A90: 81131213
	s_mul_i32 s18, s16, 24                                     // 000000002A94: 92129810
	s_waitcnt vmcnt(0)                                         // 000000002A98: BF8C0F70
	v_lshl_add_u64 v[34:35], v[26:27], 0, s[18:19]             // 000000002A9C: D2080022 0049011A
	s_and_saveexec_b64 s[18:19], s[2:3]                        // 000000002AA4: BE922002
	s_cbranch_execz 3                                          // 000000002AA8: BF880003 <print+0xab8>
	v_mov_b64_e32 v[10:11], s[14:15]                           // 000000002AAC: 7E14700E
	global_store_dwordx4 v[34:35], v[10:13], off offset:8      // 000000002AB0: DC7C8008 007F0A22
	s_or_b64 exec, exec, s[18:19]                              // 000000002AB8: 87FE127E
	s_lshl_b64 s[14:15], s[16:17], 12                          // 000000002ABC: 8E8E8C10
	v_lshl_add_u64 v[10:11], v[28:29], 0, s[14:15]             // 000000002AC0: D208000A 0039011C
	v_cmp_lt_u64_e64 vcc, s[6:7], 57                           // 000000002AC8: D0E9006A 00017206
	s_lshl_b32 s14, s10, 2                                     // 000000002AD0: 8E0E820A
	s_add_i32 s14, s14, 28                                     // 000000002AD4: 810E9C0E
	v_cndmask_b32_e32 v1, 0, v0, vcc                           // 000000002AD8: 00020080
	v_and_b32_e32 v3, 0xffffff1f, v6                           // 000000002ADC: 26060CFF FFFFFF1F
	s_and_b32 s14, s14, 0x1e0                                  // 000000002AE4: 860EFF0E 000001E0
	v_or_b32_e32 v1, v3, v1                                    // 000000002AEC: 28020303
	v_or_b32_e32 v6, s14, v1                                   // 000000002AF0: 280C020E
	v_readfirstlane_b32 s14, v10                               // 000000002AF4: 7E1C050A
	v_readfirstlane_b32 s15, v11                               // 000000002AF8: 7E1E050B
	s_nop 4                                                    // 000000002AFC: BF800004
	global_store_dwordx4 v30, v[6:9], s[14:15]                 // 000000002B00: DC7C8000 000E061E
	global_store_dwordx4 v30, v[14:17], s[14:15] offset:16     // 000000002B08: DC7C8010 000E0E1E
	global_store_dwordx4 v30, v[18:21], s[14:15] offset:32     // 000000002B10: DC7C8020 000E121E
	global_store_dwordx4 v30, v[22:25], s[14:15] offset:48     // 000000002B18: DC7C8030 000E161E
	s_and_saveexec_b64 s[14:15], s[2:3]                        // 000000002B20: BE8E2002
	s_cbranch_execz 80                                         // 000000002B24: BF880050 <print+0xc68>
	global_load_dwordx2 v[18:19], v33, s[8:9] offset:32 sc0 sc1// 000000002B28: DE558020 12080021
	global_load_dwordx2 v[6:7], v33, s[8:9] offset:40          // 000000002B30: DC548028 06080021
	v_mov_b32_e32 v16, s12                                     // 000000002B38: 7E20020C
	v_mov_b32_e32 v17, s13                                     // 000000002B3C: 7E22020D
	s_waitcnt vmcnt(0)                                         // 000000002B40: BF8C0F70
	v_readfirstlane_b32 s16, v6                                // 000000002B44: 7E200506
	v_readfirstlane_b32 s17, v7                                // 000000002B48: 7E220507
	s_and_b64 s[16:17], s[16:17], s[12:13]                     // 000000002B4C: 86900C10
	s_mul_i32 s17, s17, 24                                     // 000000002B50: 92119811
	s_mul_hi_u32 s18, s16, 24                                  // 000000002B54: 96129810
	s_mul_i32 s16, s16, 24                                     // 000000002B58: 92109810
	s_add_i32 s17, s18, s17                                    // 000000002B5C: 81111112
	v_lshl_add_u64 v[14:15], v[26:27], 0, s[16:17]             // 000000002B60: D208000E 0041011A
	global_store_dwordx2 v[14:15], v[18:19], off               // 000000002B68: DC748000 007F120E
	buffer_wbl2 sc0 sc1                                        // 000000002B70: E0A0C000 00000000
	s_waitcnt vmcnt(0)                                         // 000000002B78: BF8C0F70
	global_atomic_cmpswap_x2 v[8:9], v33, v[16:19], s[8:9] offset:32 sc0 sc1// 000000002B7C: DF858020 08081021
	s_waitcnt vmcnt(0)                                         // 000000002B84: BF8C0F70
	v_cmp_ne_u64_e32 vcc, v[8:9], v[18:19]                     // 000000002B88: 7DDA2508
	s_and_saveexec_b64 s[16:17], vcc                           // 000000002B8C: BE90206A
	s_cbranch_execz 17                                         // 000000002B90: BF880011 <print+0xbd8>
	s_mov_b64 s[18:19], 0                                      // 000000002B94: BE920180
	s_sleep 1                                                  // 000000002B98: BF8E0001
	global_store_dwordx2 v[14:15], v[8:9], off                 // 000000002B9C: DC748000 007F080E
	v_mov_b32_e32 v6, s12                                      // 000000002BA4: 7E0C020C
	v_mov_b32_e32 v7, s13                                      // 000000002BA8: 7E0E020D
	buffer_wbl2 sc0 sc1                                        // 000000002BAC: E0A0C000 00000000
	s_waitcnt vmcnt(0)                                         // 000000002BB4: BF8C0F70
	global_atomic_cmpswap_x2 v[6:7], v33, v[6:9], s[8:9] offset:32 sc0 sc1// 000000002BB8: DF858020 06080621
	s_waitcnt vmcnt(0)                                         // 000000002BC0: BF8C0F70
	v_cmp_eq_u64_e32 vcc, v[6:7], v[8:9]                       // 000000002BC4: 7DD41106
	s_or_b64 s[18:19], vcc, s[18:19]                           // 000000002BC8: 8792126A
	v_mov_b64_e32 v[8:9], v[6:7]                               // 000000002BCC: 7E107106
	s_andn2_b64 exec, exec, s[18:19]                           // 000000002BD0: 89FE127E
	s_cbranch_execnz 65520                                     // 000000002BD4: BF89FFF0 <print+0xb98>
	s_or_b64 exec, exec, s[16:17]                              // 000000002BD8: 87FE107E
	global_load_dwordx2 v[6:7], v33, s[8:9] offset:16          // 000000002BDC: DC548010 06080021
	s_mov_b64 s[18:19], exec                                   // 000000002BE4: BE92017E
	v_mbcnt_lo_u32_b32 v1, s18, 0                              // 000000002BE8: D28C0001 00010012
	v_mbcnt_hi_u32_b32 v1, s19, v1                             // 000000002BF0: D28D0001 00020213
	v_cmp_eq_u32_e32 vcc, 0, v1                                // 000000002BF8: 7D940280
	s_and_saveexec_b64 s[16:17], vcc                           // 000000002BFC: BE90206A
	s_cbranch_execz 7                                          // 000000002C00: BF880007 <print+0xc20>
	s_bcnt1_i32_b64 s18, s[18:19]                              // 000000002C04: BE920D12
	v_mov_b32_e32 v32, s18                                     // 000000002C08: 7E400212
	buffer_wbl2 sc0 sc1                                        // 000000002C0C: E0A0C000 00000000
	s_waitcnt vmcnt(0)                                         // 000000002C14: BF8C0F70
	global_atomic_add_x2 v[6:7], v[32:33], off offset:8 sc1    // 000000002C18: DF888008 007F2006
	s_or_b64 exec, exec, s[16:17]                              // 000000002C20: 87FE107E
	s_waitcnt vmcnt(0)                                         // 000000002C24: BF8C0F70
	global_load_dwordx2 v[8:9], v[6:7], off offset:16          // 000000002C28: DC548010 087F0006
	s_waitcnt vmcnt(0)                                         // 000000002C30: BF8C0F70
	v_cmp_eq_u64_e32 vcc, 0, v[8:9]                            // 000000002C34: 7DD41080
	s_cbranch_vccnz 11                                         // 000000002C38: BF87000B <print+0xc68>
	global_load_dword v32, v[6:7], off offset:24               // 000000002C3C: DC508018 207F0006
	s_waitcnt vmcnt(0)                                         // 000000002C44: BF8C0F70
	v_readfirstlane_b32 s16, v32                               // 000000002C48: 7E200520
	s_and_b32 m0, s16, 0xffffff                                // 000000002C4C: 867CFF10 00FFFFFF
	buffer_wbl2 sc0 sc1                                        // 000000002C54: E0A0C000 00000000
	global_store_dwordx2 v[8:9], v[32:33], off sc0 sc1         // 000000002C5C: DE758000 007F2008
	s_sendmsg sendmsg(MSG_INTERRUPT)                           // 000000002C64: BF900001
	s_or_b64 exec, exec, s[14:15]                              // 000000002C68: 87FE0E7E
	v_mov_b32_e32 v31, v33                                     // 000000002C6C: 7E3E0321
	v_lshl_add_u64 v[6:7], v[10:11], 0, v[30:31]               // 000000002C70: D2080006 0479010A
	s_branch 8                                                 // 000000002C78: BF820008 <print+0xc9c>
	s_or_b64 exec, exec, s[14:15]                              // 000000002C7C: 87FE0E7E
	v_readfirstlane_b32 s14, v1                                // 000000002C80: 7E1C0501
	s_cmp_eq_u32 s14, 0                                        // 000000002C84: BF06800E
	s_cbranch_scc1 3                                           // 000000002C88: BF850003 <print+0xc98>
	s_sleep 1                                                  // 000000002C8C: BF8E0001
	s_cbranch_execnz 2                                         // 000000002C90: BF890002 <print+0xc9c>
	s_branch 11                                                // 000000002C94: BF82000B <print+0xcc4>
	s_branch 10                                                // 000000002C98: BF82000A <print+0xcc4>
	v_mov_b32_e32 v1, 1                                        // 000000002C9C: 7E020281
	s_and_saveexec_b64 s[14:15], s[2:3]                        // 000000002CA0: BE8E2002
	s_cbranch_execz 65525                                      // 000000002CA4: BF88FFF5 <print+0xc7c>
	global_load_dword v1, v[34:35], off offset:20 sc0 sc1      // 000000002CA8: DE518014 017F0022
	s_waitcnt vmcnt(0)                                         // 000000002CB0: BF8C0F70
	buffer_inv sc0 sc1                                         // 000000002CB4: E0A4C000 00000000
	v_and_b32_e32 v1, 1, v1                                    // 000000002CBC: 26020281
	s_branch 65518                                             // 000000002CC0: BF82FFEE <print+0xc7c>
	global_load_dwordx2 v[6:7], v[6:7], off                    // 000000002CC4: DC548000 067F0006
	s_and_saveexec_b64 s[14:15], s[2:3]                        // 000000002CCC: BE8E2002
	s_cbranch_execz 65048                                      // 000000002CD0: BF88FE18 <print+0x534>
	global_load_dwordx2 v[8:9], v33, s[8:9] offset:40          // 000000002CD4: DC548028 08080021
	global_load_dwordx2 v[18:19], v33, s[8:9] offset:24 sc0 sc1// 000000002CDC: DE558018 12080021
	global_load_dwordx2 v[10:11], v33, s[8:9]                  // 000000002CE4: DC548000 0A080021
	s_waitcnt vmcnt(2)                                         // 000000002CEC: BF8C0F72
	v_readfirstlane_b32 s16, v8                                // 000000002CF0: 7E200508
	v_readfirstlane_b32 s17, v9                                // 000000002CF4: 7E220509
	s_add_u32 s18, s16, 1                                      // 000000002CF8: 80128110
	s_addc_u32 s19, s17, 0                                     // 000000002CFC: 82138011
	s_add_u32 s2, s18, s12                                     // 000000002D00: 80020C12
	s_addc_u32 s3, s19, s13                                    // 000000002D04: 82030D13
	s_cmp_eq_u64 s[2:3], 0                                     // 000000002D08: BF128002
	s_cselect_b32 s3, s19, s3                                  // 000000002D0C: 85030313
	s_cselect_b32 s2, s18, s2                                  // 000000002D10: 85020212
	s_and_b64 s[12:13], s[2:3], s[16:17]                       // 000000002D14: 868C1002
	s_mul_i32 s13, s13, 24                                     // 000000002D18: 920D980D
	s_mul_hi_u32 s16, s12, 24                                  // 000000002D1C: 9610980C
	s_mul_i32 s12, s12, 24                                     // 000000002D20: 920C980C
	s_add_i32 s13, s16, s13                                    // 000000002D24: 810D0D10
	s_waitcnt vmcnt(0)                                         // 000000002D28: BF8C0F70
	v_lshl_add_u64 v[14:15], v[10:11], 0, s[12:13]             // 000000002D2C: D208000E 0031010A
	v_mov_b32_e32 v16, s2                                      // 000000002D34: 7E200202
	global_store_dwordx2 v[14:15], v[18:19], off               // 000000002D38: DC748000 007F120E
	v_mov_b32_e32 v17, s3                                      // 000000002D40: 7E220203
	buffer_wbl2 sc0 sc1                                        // 000000002D44: E0A0C000 00000000
	s_waitcnt vmcnt(0)                                         // 000000002D4C: BF8C0F70
	global_atomic_cmpswap_x2 v[10:11], v33, v[16:19], s[8:9] offset:24 sc0 sc1// 000000002D50: DF858018 0A081021
	s_waitcnt vmcnt(0)                                         // 000000002D58: BF8C0F70
	v_cmp_ne_u64_e32 vcc, v[10:11], v[18:19]                   // 000000002D5C: 7DDA250A
	s_and_b64 exec, exec, vcc                                  // 000000002D60: 86FE6A7E
	s_cbranch_execz 65011                                      // 000000002D64: BF88FDF3 <print+0x534>
	s_mov_b64 s[12:13], 0                                      // 000000002D68: BE8C0180
	s_sleep 1                                                  // 000000002D6C: BF8E0001
	global_store_dwordx2 v[14:15], v[10:11], off               // 000000002D70: DC748000 007F0A0E
	v_mov_b32_e32 v8, s2                                       // 000000002D78: 7E100202
	v_mov_b32_e32 v9, s3                                       // 000000002D7C: 7E120203
	buffer_wbl2 sc0 sc1                                        // 000000002D80: E0A0C000 00000000
	s_waitcnt vmcnt(0)                                         // 000000002D88: BF8C0F70
	global_atomic_cmpswap_x2 v[8:9], v33, v[8:11], s[8:9] offset:24 sc0 sc1// 000000002D8C: DF858018 08080821
	s_waitcnt vmcnt(0)                                         // 000000002D94: BF8C0F70
	v_cmp_eq_u64_e32 vcc, v[8:9], v[10:11]                     // 000000002D98: 7DD41508
	s_or_b64 s[12:13], vcc, s[12:13]                           // 000000002D9C: 878C0C6A
	v_mov_b64_e32 v[10:11], v[8:9]                             // 000000002DA0: 7E147108
	s_andn2_b64 exec, exec, s[12:13]                           // 000000002DA4: 89FE0C7E
	s_cbranch_execnz 65520                                     // 000000002DA8: BF89FFF0 <print+0xd6c>
	s_branch 64993                                             // 000000002DAC: BF82FDE1 <print+0x534>
	s_branch 294                                               // 000000002DB0: BF820126 <print+0x124c>
	s_cbranch_execz 293                                        // 000000002DB4: BF880125 <print+0x124c>
	v_readfirstlane_b32 s2, v36                                // 000000002DB8: 7E040524
	v_mov_b64_e32 v[0:1], 0                                    // 000000002DBC: 7E007080
	s_nop 0                                                    // 000000002DC0: BF800000
	v_cmp_eq_u32_e64 s[2:3], s2, v36                           // 000000002DC4: D0CA0002 00024802
	s_and_saveexec_b64 s[4:5], s[2:3]                          // 000000002DCC: BE842002
	s_cbranch_execz 65                                         // 000000002DD0: BF880041 <print+0xed8>
	v_mov_b32_e32 v3, 0                                        // 000000002DD4: 7E060280
	global_load_dwordx2 v[8:9], v3, s[8:9] offset:24 sc0 sc1   // 000000002DD8: DE558018 08080003
	s_waitcnt vmcnt(0)                                         // 000000002DE0: BF8C0F70
	buffer_inv sc0 sc1                                         // 000000002DE4: E0A4C000 00000000
	global_load_dwordx2 v[0:1], v3, s[8:9] offset:40           // 000000002DEC: DC548028 00080003
	global_load_dwordx2 v[6:7], v3, s[8:9]                     // 000000002DF4: DC548000 06080003
	s_waitcnt vmcnt(1)                                         // 000000002DFC: BF8C0F71
	v_and_b32_e32 v0, v0, v8                                   // 000000002E00: 26001100
	v_and_b32_e32 v1, v1, v9                                   // 000000002E04: 26021301
	v_mul_lo_u32 v1, v1, 24                                    // 000000002E08: D2850001 00013101
	v_mul_hi_u32 v10, v0, 24                                   // 000000002E10: D286000A 00013100
	v_add_u32_e32 v1, v10, v1                                  // 000000002E18: 6802030A
	v_mul_lo_u32 v0, v0, 24                                    // 000000002E1C: D2850000 00013100
	s_waitcnt vmcnt(0)                                         // 000000002E24: BF8C0F70
	v_lshl_add_u64 v[0:1], v[6:7], 0, v[0:1]                   // 000000002E28: D2080000 04010106
	global_load_dwordx2 v[6:7], v[0:1], off sc0 sc1            // 000000002E30: DE558000 067F0000
	s_waitcnt vmcnt(0)                                         // 000000002E38: BF8C0F70
	global_atomic_cmpswap_x2 v[0:1], v3, v[6:9], s[8:9] offset:24 sc0 sc1// 000000002E3C: DF858018 00080603
	s_waitcnt vmcnt(0)                                         // 000000002E44: BF8C0F70
	buffer_inv sc0 sc1                                         // 000000002E48: E0A4C000 00000000
	v_cmp_ne_u64_e32 vcc, v[0:1], v[8:9]                       // 000000002E50: 7DDA1100
	s_and_saveexec_b64 s[6:7], vcc                             // 000000002E54: BE86206A
	s_cbranch_execz 30                                         // 000000002E58: BF88001E <print+0xed4>
	s_mov_b64 s[10:11], 0                                      // 000000002E5C: BE8A0180
	s_sleep 1                                                  // 000000002E60: BF8E0001
	global_load_dwordx2 v[6:7], v3, s[8:9] offset:40           // 000000002E64: DC548028 06080003
	global_load_dwordx2 v[10:11], v3, s[8:9]                   // 000000002E6C: DC548000 0A080003
	v_mov_b64_e32 v[8:9], v[0:1]                               // 000000002E74: 7E107100
	s_waitcnt vmcnt(1)                                         // 000000002E78: BF8C0F71
	v_and_b32_e32 v0, v6, v8                                   // 000000002E7C: 26001106
	s_waitcnt vmcnt(0)                                         // 000000002E80: BF8C0F70
	v_mad_u64_u32 v[0:1], s[12:13], v0, 24, v[10:11]           // 000000002E84: D1E80C00 04293100
	v_and_b32_e32 v7, v7, v9                                   // 000000002E8C: 260E1307
	v_mov_b32_e32 v6, v1                                       // 000000002E90: 7E0C0301
	v_mad_u64_u32 v[6:7], s[12:13], v7, 24, v[6:7]             // 000000002E94: D1E80C06 04193107
	v_mov_b32_e32 v1, v6                                       // 000000002E9C: 7E020306
	global_load_dwordx2 v[6:7], v[0:1], off sc0 sc1            // 000000002EA0: DE558000 067F0000
	s_waitcnt vmcnt(0)                                         // 000000002EA8: BF8C0F70
	global_atomic_cmpswap_x2 v[0:1], v3, v[6:9], s[8:9] offset:24 sc0 sc1// 000000002EAC: DF858018 00080603
	s_waitcnt vmcnt(0)                                         // 000000002EB4: BF8C0F70
	buffer_inv sc0 sc1                                         // 000000002EB8: E0A4C000 00000000
	v_cmp_eq_u64_e32 vcc, v[0:1], v[8:9]                       // 000000002EC0: 7DD41100
	s_or_b64 s[10:11], vcc, s[10:11]                           // 000000002EC4: 878A0A6A
	s_andn2_b64 exec, exec, s[10:11]                           // 000000002EC8: 89FE0A7E
	s_cbranch_execnz 65508                                     // 000000002ECC: BF89FFE4 <print+0xe60>
	s_or_b64 exec, exec, s[10:11]                              // 000000002ED0: 87FE0A7E
	s_or_b64 exec, exec, s[6:7]                                // 000000002ED4: 87FE067E
	s_or_b64 exec, exec, s[4:5]                                // 000000002ED8: 87FE047E
	v_mov_b32_e32 v31, 0                                       // 000000002EDC: 7E3E0280
	global_load_dwordx2 v[6:7], v31, s[8:9] offset:40          // 000000002EE0: DC548028 0608001F
	global_load_dwordx4 v[8:11], v31, s[8:9]                   // 000000002EE8: DC5C8000 0808001F
	v_readfirstlane_b32 s5, v1                                 // 000000002EF0: 7E0A0501
	v_readfirstlane_b32 s4, v0                                 // 000000002EF4: 7E080500
	s_mov_b64 s[6:7], exec                                     // 000000002EF8: BE86017E
	s_waitcnt vmcnt(1)                                         // 000000002EFC: BF8C0F71
	v_readfirstlane_b32 s10, v6                                // 000000002F00: 7E140506
	v_readfirstlane_b32 s11, v7                                // 000000002F04: 7E160507
	s_and_b64 s[10:11], s[10:11], s[4:5]                       // 000000002F08: 868A040A
	s_mul_i32 s12, s11, 24                                     // 000000002F0C: 920C980B
	s_mul_hi_u32 s13, s10, 24                                  // 000000002F10: 960D980A
	s_add_i32 s13, s13, s12                                    // 000000002F14: 810D0C0D
	s_mul_i32 s12, s10, 24                                     // 000000002F18: 920C980A
	s_waitcnt vmcnt(0)                                         // 000000002F1C: BF8C0F70
	v_lshl_add_u64 v[0:1], v[8:9], 0, s[12:13]                 // 000000002F20: D2080000 00310108
	s_and_saveexec_b64 s[12:13], s[2:3]                        // 000000002F28: BE8C2002
	s_cbranch_execz 5                                          // 000000002F2C: BF880005 <print+0xf44>
	v_mov_b64_e32 v[12:13], s[6:7]                             // 000000002F30: 7E187006
	v_mov_b32_e32 v14, 2                                       // 000000002F34: 7E1C0282
	v_mov_b32_e32 v15, 1                                       // 000000002F38: 7E1E0281
	global_store_dwordx4 v[0:1], v[12:15], off offset:8        // 000000002F3C: DC7C8008 007F0C00
	s_or_b64 exec, exec, s[12:13]                              // 000000002F44: 87FE0C7E
	s_lshl_b64 s[6:7], s[10:11], 12                            // 000000002F48: 8E868C0A
	v_lshl_add_u64 v[10:11], v[10:11], 0, s[6:7]               // 000000002F4C: D208000A 0019010A
	s_movk_i32 s6, 0xff1f                                      // 000000002F54: B006FF1F
	s_mov_b32 s12, 0                                           // 000000002F58: BE8C0080
	v_and_or_b32 v4, v4, s6, 32                                // 000000002F5C: D2010004 02800D04
	v_mov_b32_e32 v6, v31                                      // 000000002F64: 7E0C031F
	v_mov_b32_e32 v7, v31                                      // 000000002F68: 7E0E031F
	v_readfirstlane_b32 s6, v10                                // 000000002F6C: 7E0C050A
	v_readfirstlane_b32 s7, v11                                // 000000002F70: 7E0E050B
	s_mov_b32 s13, s12                                         // 000000002F74: BE8D000C
	s_mov_b32 s14, s12                                         // 000000002F78: BE8E000C
	s_mov_b32 s15, s12                                         // 000000002F7C: BE8F000C
	s_nop 1                                                    // 000000002F80: BF800001
	global_store_dwordx4 v30, v[4:7], s[6:7]                   // 000000002F84: DC7C8000 0006041E
	s_nop 1                                                    // 000000002F8C: BF800001
	v_mov_b64_e32 v[4:5], s[12:13]                             // 000000002F90: 7E08700C
	v_mov_b64_e32 v[6:7], s[14:15]                             // 000000002F94: 7E0C700E
	global_store_dwordx4 v30, v[4:7], s[6:7] offset:16         // 000000002F98: DC7C8010 0006041E
	global_store_dwordx4 v30, v[4:7], s[6:7] offset:32         // 000000002FA0: DC7C8020 0006041E
	global_store_dwordx4 v30, v[4:7], s[6:7] offset:48         // 000000002FA8: DC7C8030 0006041E
	s_and_saveexec_b64 s[6:7], s[2:3]                          // 000000002FB0: BE862002
	s_cbranch_execz 83                                         // 000000002FB4: BF880053 <print+0x1104>
	v_mov_b32_e32 v3, 0                                        // 000000002FB8: 7E060280
	global_load_dwordx2 v[14:15], v3, s[8:9] offset:32 sc0 sc1 // 000000002FBC: DE558020 0E080003
	global_load_dwordx2 v[4:5], v3, s[8:9] offset:40           // 000000002FC4: DC548028 04080003
	v_mov_b32_e32 v12, s4                                      // 000000002FCC: 7E180204
	v_mov_b32_e32 v13, s5                                      // 000000002FD0: 7E1A0205
	s_waitcnt vmcnt(0)                                         // 000000002FD4: BF8C0F70
	v_readfirstlane_b32 s10, v4                                // 000000002FD8: 7E140504
	v_readfirstlane_b32 s11, v5                                // 000000002FDC: 7E160505
	s_and_b64 s[10:11], s[10:11], s[4:5]                       // 000000002FE0: 868A040A
	s_mul_i32 s11, s11, 24                                     // 000000002FE4: 920B980B
	s_mul_hi_u32 s12, s10, 24                                  // 000000002FE8: 960C980A
	s_mul_i32 s10, s10, 24                                     // 000000002FEC: 920A980A
	s_add_i32 s11, s12, s11                                    // 000000002FF0: 810B0B0C
	v_lshl_add_u64 v[8:9], v[8:9], 0, s[10:11]                 // 000000002FF4: D2080008 00290108
	global_store_dwordx2 v[8:9], v[14:15], off                 // 000000002FFC: DC748000 007F0E08
	buffer_wbl2 sc0 sc1                                        // 000000003004: E0A0C000 00000000
	s_waitcnt vmcnt(0)                                         // 00000000300C: BF8C0F70
	global_atomic_cmpswap_x2 v[6:7], v3, v[12:15], s[8:9] offset:32 sc0 sc1// 000000003010: DF858020 06080C03
	s_waitcnt vmcnt(0)                                         // 000000003018: BF8C0F70
	v_cmp_ne_u64_e32 vcc, v[6:7], v[14:15]                     // 00000000301C: 7DDA1D06
	s_and_saveexec_b64 s[10:11], vcc                           // 000000003020: BE8A206A
	s_cbranch_execz 17                                         // 000000003024: BF880011 <print+0x106c>
	s_mov_b64 s[12:13], 0                                      // 000000003028: BE8C0180
	s_sleep 1                                                  // 00000000302C: BF8E0001
	global_store_dwordx2 v[8:9], v[6:7], off                   // 000000003030: DC748000 007F0608
	v_mov_b32_e32 v4, s4                                       // 000000003038: 7E080204
	v_mov_b32_e32 v5, s5                                       // 00000000303C: 7E0A0205
	buffer_wbl2 sc0 sc1                                        // 000000003040: E0A0C000 00000000
	s_waitcnt vmcnt(0)                                         // 000000003048: BF8C0F70
	global_atomic_cmpswap_x2 v[4:5], v3, v[4:7], s[8:9] offset:32 sc0 sc1// 00000000304C: DF858020 04080403
	s_waitcnt vmcnt(0)                                         // 000000003054: BF8C0F70
	v_cmp_eq_u64_e32 vcc, v[4:5], v[6:7]                       // 000000003058: 7DD40D04
	s_or_b64 s[12:13], vcc, s[12:13]                           // 00000000305C: 878C0C6A
	v_mov_b64_e32 v[6:7], v[4:5]                               // 000000003060: 7E0C7104
	s_andn2_b64 exec, exec, s[12:13]                           // 000000003064: 89FE0C7E
	s_cbranch_execnz 65520                                     // 000000003068: BF89FFF0 <print+0x102c>
	s_or_b64 exec, exec, s[10:11]                              // 00000000306C: 87FE0A7E
	v_mov_b32_e32 v7, 0                                        // 000000003070: 7E0E0280
	global_load_dwordx2 v[4:5], v7, s[8:9] offset:16           // 000000003074: DC548010 04080007
	s_mov_b64 s[10:11], exec                                   // 00000000307C: BE8A017E
	v_mbcnt_lo_u32_b32 v3, s10, 0                              // 000000003080: D28C0003 0001000A
	v_mbcnt_hi_u32_b32 v3, s11, v3                             // 000000003088: D28D0003 0002060B
	v_cmp_eq_u32_e32 vcc, 0, v3                                // 000000003090: 7D940680
	s_and_saveexec_b64 s[12:13], vcc                           // 000000003094: BE8C206A
	s_cbranch_execz 7                                          // 000000003098: BF880007 <print+0x10b8>
	s_bcnt1_i32_b64 s10, s[10:11]                              // 00000000309C: BE8A0D0A
	v_mov_b32_e32 v6, s10                                      // 0000000030A0: 7E0C020A
	buffer_wbl2 sc0 sc1                                        // 0000000030A4: E0A0C000 00000000
	s_waitcnt vmcnt(0)                                         // 0000000030AC: BF8C0F70
	global_atomic_add_x2 v[4:5], v[6:7], off offset:8 sc1      // 0000000030B0: DF888008 007F0604
	s_or_b64 exec, exec, s[12:13]                              // 0000000030B8: 87FE0C7E
	s_waitcnt vmcnt(0)                                         // 0000000030BC: BF8C0F70
	global_load_dwordx2 v[6:7], v[4:5], off offset:16          // 0000000030C0: DC548010 067F0004
	s_waitcnt vmcnt(0)                                         // 0000000030C8: BF8C0F70
	v_cmp_eq_u64_e32 vcc, 0, v[6:7]                            // 0000000030CC: 7DD40C80
	s_cbranch_vccnz 12                                         // 0000000030D0: BF87000C <print+0x1104>
	global_load_dword v4, v[4:5], off offset:24                // 0000000030D4: DC508018 047F0004
	v_mov_b32_e32 v5, 0                                        // 0000000030DC: 7E0A0280
	s_waitcnt vmcnt(0)                                         // 0000000030E0: BF8C0F70
	v_readfirstlane_b32 s10, v4                                // 0000000030E4: 7E140504
	s_and_b32 m0, s10, 0xffffff                                // 0000000030E8: 867CFF0A 00FFFFFF
	buffer_wbl2 sc0 sc1                                        // 0000000030F0: E0A0C000 00000000
	global_store_dwordx2 v[6:7], v[4:5], off sc0 sc1           // 0000000030F8: DE758000 007F0406
	s_sendmsg sendmsg(MSG_INTERRUPT)                           // 000000003100: BF900001
	s_or_b64 exec, exec, s[6:7]                                // 000000003104: 87FE067E
	v_lshl_add_u64 v[4:5], v[10:11], 0, v[30:31]               // 000000003108: D2080004 0479010A
	s_branch 8                                                 // 000000003110: BF820008 <print+0x1134>
	s_or_b64 exec, exec, s[6:7]                                // 000000003114: 87FE067E
	v_readfirstlane_b32 s6, v3                                 // 000000003118: 7E0C0503
	s_cmp_eq_u32 s6, 0                                         // 00000000311C: BF068006
	s_cbranch_scc1 3                                           // 000000003120: BF850003 <print+0x1130>
	s_sleep 1                                                  // 000000003124: BF8E0001
	s_cbranch_execnz 2                                         // 000000003128: BF890002 <print+0x1134>
	s_branch 11                                                // 00000000312C: BF82000B <print+0x115c>
	s_branch 10                                                // 000000003130: BF82000A <print+0x115c>
	v_mov_b32_e32 v3, 1                                        // 000000003134: 7E060281
	s_and_saveexec_b64 s[6:7], s[2:3]                          // 000000003138: BE862002
	s_cbranch_execz 65525                                      // 00000000313C: BF88FFF5 <print+0x1114>
	global_load_dword v3, v[0:1], off offset:20 sc0 sc1        // 000000003140: DE518014 037F0000
	s_waitcnt vmcnt(0)                                         // 000000003148: BF8C0F70
	buffer_inv sc0 sc1                                         // 00000000314C: E0A4C000 00000000
	v_and_b32_e32 v3, 1, v3                                    // 000000003154: 26060681
	s_branch 65518                                             // 000000003158: BF82FFEE <print+0x1114>
	global_load_dwordx2 v[6:7], v[4:5], off                    // 00000000315C: DC548000 067F0004
	s_and_saveexec_b64 s[6:7], s[2:3]                          // 000000003164: BE862002
	s_cbranch_execz 55                                         // 000000003168: BF880037 <print+0x1248>
	v_mov_b32_e32 v3, 0                                        // 00000000316C: 7E060280
	global_load_dwordx2 v[0:1], v3, s[8:9] offset:40           // 000000003170: DC548028 00080003
	global_load_dwordx2 v[12:13], v3, s[8:9] offset:24 sc0 sc1 // 000000003178: DE558018 0C080003
	global_load_dwordx2 v[4:5], v3, s[8:9]                     // 000000003180: DC548000 04080003
	s_waitcnt vmcnt(2)                                         // 000000003188: BF8C0F72
	v_readfirstlane_b32 s10, v0                                // 00000000318C: 7E140500
	v_readfirstlane_b32 s11, v1                                // 000000003190: 7E160501
	s_add_u32 s12, s10, 1                                      // 000000003194: 800C810A
	s_addc_u32 s13, s11, 0                                     // 000000003198: 820D800B
	s_add_u32 s2, s12, s4                                      // 00000000319C: 8002040C
	s_addc_u32 s3, s13, s5                                     // 0000000031A0: 8203050D
	s_cmp_eq_u64 s[2:3], 0                                     // 0000000031A4: BF128002
	s_cselect_b32 s3, s13, s3                                  // 0000000031A8: 8503030D
	s_cselect_b32 s2, s12, s2                                  // 0000000031AC: 8502020C
	s_and_b64 s[4:5], s[2:3], s[10:11]                         // 0000000031B0: 86840A02
	s_mul_i32 s5, s5, 24                                       // 0000000031B4: 92059805
	s_mul_hi_u32 s10, s4, 24                                   // 0000000031B8: 960A9804
	s_mul_i32 s4, s4, 24                                       // 0000000031BC: 92049804
	s_add_i32 s5, s10, s5                                      // 0000000031C0: 8105050A
	s_waitcnt vmcnt(0)                                         // 0000000031C4: BF8C0F70
	v_lshl_add_u64 v[0:1], v[4:5], 0, s[4:5]                   // 0000000031C8: D2080000 00110104
	v_mov_b32_e32 v10, s2                                      // 0000000031D0: 7E140202
	global_store_dwordx2 v[0:1], v[12:13], off                 // 0000000031D4: DC748000 007F0C00
	v_mov_b32_e32 v11, s3                                      // 0000000031DC: 7E160203
	buffer_wbl2 sc0 sc1                                        // 0000000031E0: E0A0C000 00000000
	s_waitcnt vmcnt(0)                                         // 0000000031E8: BF8C0F70
	global_atomic_cmpswap_x2 v[10:11], v3, v[10:13], s[8:9] offset:24 sc0 sc1// 0000000031EC: DF858018 0A080A03
	s_mov_b64 s[4:5], 0                                        // 0000000031F4: BE840180
	s_waitcnt vmcnt(0)                                         // 0000000031F8: BF8C0F70
	v_cmp_ne_u64_e32 vcc, v[10:11], v[12:13]                   // 0000000031FC: 7DDA190A
	s_and_b64 exec, exec, vcc                                  // 000000003200: 86FE6A7E
	s_cbranch_execz 16                                         // 000000003204: BF880010 <print+0x1248>
	s_sleep 1                                                  // 000000003208: BF8E0001
	global_store_dwordx2 v[0:1], v[10:11], off                 // 00000000320C: DC748000 007F0A00
	v_mov_b32_e32 v8, s2                                       // 000000003214: 7E100202
	v_mov_b32_e32 v9, s3                                       // 000000003218: 7E120203
	buffer_wbl2 sc0 sc1                                        // 00000000321C: E0A0C000 00000000
	s_waitcnt vmcnt(0)                                         // 000000003224: BF8C0F70
	global_atomic_cmpswap_x2 v[4:5], v3, v[8:11], s[8:9] offset:24 sc0 sc1// 000000003228: DF858018 04080803
	s_waitcnt vmcnt(0)                                         // 000000003230: BF8C0F70
	v_cmp_eq_u64_e32 vcc, v[4:5], v[10:11]                     // 000000003234: 7DD41504
	s_or_b64 s[4:5], vcc, s[4:5]                               // 000000003238: 8784046A
	v_mov_b64_e32 v[10:11], v[4:5]                             // 00000000323C: 7E147104
	s_andn2_b64 exec, exec, s[4:5]                             // 000000003240: 89FE047E
	s_cbranch_execnz 65520                                     // 000000003244: BF89FFF0 <print+0x1208>
	s_or_b64 exec, exec, s[6:7]                                // 000000003248: 87FE067E
	v_readfirstlane_b32 s2, v36                                // 00000000324C: 7E040524
	v_mov_b64_e32 v[0:1], 0                                    // 000000003250: 7E007080
	s_nop 0                                                    // 000000003254: BF800000
	v_cmp_eq_u32_e64 s[2:3], s2, v36                           // 000000003258: D0CA0002 00024802
	s_and_saveexec_b64 s[4:5], s[2:3]                          // 000000003260: BE842002
	s_cbranch_execz 65                                         // 000000003264: BF880041 <print+0x136c>
	v_mov_b32_e32 v3, 0                                        // 000000003268: 7E060280
	global_load_dwordx2 v[10:11], v3, s[8:9] offset:24 sc0 sc1 // 00000000326C: DE558018 0A080003
	s_waitcnt vmcnt(0)                                         // 000000003274: BF8C0F70
	buffer_inv sc0 sc1                                         // 000000003278: E0A4C000 00000000
	global_load_dwordx2 v[0:1], v3, s[8:9] offset:40           // 000000003280: DC548028 00080003
	global_load_dwordx2 v[4:5], v3, s[8:9]                     // 000000003288: DC548000 04080003
	s_waitcnt vmcnt(1)                                         // 000000003290: BF8C0F71
	v_and_b32_e32 v0, v0, v10                                  // 000000003294: 26001500
	v_and_b32_e32 v1, v1, v11                                  // 000000003298: 26021701
	v_mul_lo_u32 v1, v1, 24                                    // 00000000329C: D2850001 00013101
	v_mul_hi_u32 v8, v0, 24                                    // 0000000032A4: D2860008 00013100
	v_add_u32_e32 v1, v8, v1                                   // 0000000032AC: 68020308
	v_mul_lo_u32 v0, v0, 24                                    // 0000000032B0: D2850000 00013100
	s_waitcnt vmcnt(0)                                         // 0000000032B8: BF8C0F70
	v_lshl_add_u64 v[0:1], v[4:5], 0, v[0:1]                   // 0000000032BC: D2080000 04010104
	global_load_dwordx2 v[8:9], v[0:1], off sc0 sc1            // 0000000032C4: DE558000 087F0000
	s_waitcnt vmcnt(0)                                         // 0000000032CC: BF8C0F70
	global_atomic_cmpswap_x2 v[0:1], v3, v[8:11], s[8:9] offset:24 sc0 sc1// 0000000032D0: DF858018 00080803
	s_waitcnt vmcnt(0)                                         // 0000000032D8: BF8C0F70
	buffer_inv sc0 sc1                                         // 0000000032DC: E0A4C000 00000000
	v_cmp_ne_u64_e32 vcc, v[0:1], v[10:11]                     // 0000000032E4: 7DDA1500
	s_and_saveexec_b64 s[6:7], vcc                             // 0000000032E8: BE86206A
	s_cbranch_execz 30                                         // 0000000032EC: BF88001E <print+0x1368>
	s_mov_b64 s[10:11], 0                                      // 0000000032F0: BE8A0180
	s_sleep 1                                                  // 0000000032F4: BF8E0001
	global_load_dwordx2 v[4:5], v3, s[8:9] offset:40           // 0000000032F8: DC548028 04080003
	global_load_dwordx2 v[8:9], v3, s[8:9]                     // 000000003300: DC548000 08080003
	v_mov_b64_e32 v[10:11], v[0:1]                             // 000000003308: 7E147100
	s_waitcnt vmcnt(1)                                         // 00000000330C: BF8C0F71
	v_and_b32_e32 v0, v4, v10                                  // 000000003310: 26001504
	s_waitcnt vmcnt(0)                                         // 000000003314: BF8C0F70
	v_mad_u64_u32 v[0:1], s[12:13], v0, 24, v[8:9]             // 000000003318: D1E80C00 04213100
	v_and_b32_e32 v5, v5, v11                                  // 000000003320: 260A1705
	v_mov_b32_e32 v4, v1                                       // 000000003324: 7E080301
	v_mad_u64_u32 v[4:5], s[12:13], v5, 24, v[4:5]             // 000000003328: D1E80C04 04113105
	v_mov_b32_e32 v1, v4                                       // 000000003330: 7E020304
	global_load_dwordx2 v[8:9], v[0:1], off sc0 sc1            // 000000003334: DE558000 087F0000
	s_waitcnt vmcnt(0)                                         // 00000000333C: BF8C0F70
	global_atomic_cmpswap_x2 v[0:1], v3, v[8:11], s[8:9] offset:24 sc0 sc1// 000000003340: DF858018 00080803
	s_waitcnt vmcnt(0)                                         // 000000003348: BF8C0F70
	buffer_inv sc0 sc1                                         // 00000000334C: E0A4C000 00000000
	v_cmp_eq_u64_e32 vcc, v[0:1], v[10:11]                     // 000000003354: 7DD41500
	s_or_b64 s[10:11], vcc, s[10:11]                           // 000000003358: 878A0A6A
	s_andn2_b64 exec, exec, s[10:11]                           // 00000000335C: 89FE0A7E
	s_cbranch_execnz 65508                                     // 000000003360: BF89FFE4 <print+0x12f4>
	s_or_b64 exec, exec, s[10:11]                              // 000000003364: 87FE0A7E
	s_or_b64 exec, exec, s[6:7]                                // 000000003368: 87FE067E
	s_or_b64 exec, exec, s[4:5]                                // 00000000336C: 87FE047E
	v_mov_b32_e32 v3, 0                                        // 000000003370: 7E060280
	global_load_dwordx2 v[4:5], v3, s[8:9] offset:40           // 000000003374: DC548028 04080003
	global_load_dwordx4 v[10:13], v3, s[8:9]                   // 00000000337C: DC5C8000 0A080003
	v_readfirstlane_b32 s5, v1                                 // 000000003384: 7E0A0501
	v_readfirstlane_b32 s4, v0                                 // 000000003388: 7E080500
	s_mov_b64 s[6:7], exec                                     // 00000000338C: BE86017E
	s_waitcnt vmcnt(1)                                         // 000000003390: BF8C0F71
	v_readfirstlane_b32 s10, v4                                // 000000003394: 7E140504
	v_readfirstlane_b32 s11, v5                                // 000000003398: 7E160505
	s_and_b64 s[10:11], s[10:11], s[4:5]                       // 00000000339C: 868A040A
	s_mul_i32 s12, s11, 24                                     // 0000000033A0: 920C980B
	s_mul_hi_u32 s13, s10, 24                                  // 0000000033A4: 960D980A
	s_add_i32 s13, s13, s12                                    // 0000000033A8: 810D0C0D
	s_mul_i32 s12, s10, 24                                     // 0000000033AC: 920C980A
	s_waitcnt vmcnt(0)                                         // 0000000033B0: BF8C0F70
	v_lshl_add_u64 v[0:1], v[10:11], 0, s[12:13]               // 0000000033B4: D2080000 0031010A
	s_and_saveexec_b64 s[12:13], s[2:3]                        // 0000000033BC: BE8C2002
	s_cbranch_execz 5                                          // 0000000033C0: BF880005 <print+0x13d8>
	v_mov_b64_e32 v[14:15], s[6:7]                             // 0000000033C4: 7E1C7006
	v_mov_b32_e32 v16, 2                                       // 0000000033C8: 7E200282
	v_mov_b32_e32 v17, 1                                       // 0000000033CC: 7E220281
	global_store_dwordx4 v[0:1], v[14:17], off offset:8        // 0000000033D0: DC7C8008 007F0E00
	s_or_b64 exec, exec, s[12:13]                              // 0000000033D8: 87FE0C7E
	s_lshl_b64 s[6:7], s[10:11], 12                            // 0000000033DC: 8E868C0A
	v_lshl_add_u64 v[12:13], v[12:13], 0, s[6:7]               // 0000000033E0: D208000C 0019010C
	s_movk_i32 s6, 0xff1f                                      // 0000000033E8: B006FF1F
	s_mov_b32 s12, 0                                           // 0000000033EC: BE8C0080
	v_and_or_b32 v6, v6, s6, 32                                // 0000000033F0: D2010006 02800D06
	v_mov_b32_e32 v8, v2                                       // 0000000033F8: 7E100302
	v_mov_b32_e32 v9, v3                                       // 0000000033FC: 7E120303
	v_readfirstlane_b32 s6, v12                                // 000000003400: 7E0C050C
	v_readfirstlane_b32 s7, v13                                // 000000003404: 7E0E050D
	s_mov_b32 s13, s12                                         // 000000003408: BE8D000C
	s_mov_b32 s14, s12                                         // 00000000340C: BE8E000C
	s_mov_b32 s15, s12                                         // 000000003410: BE8F000C
	v_mov_b32_e32 v31, v3                                      // 000000003414: 7E3E0303
	s_nop 0                                                    // 000000003418: BF800000
	global_store_dwordx4 v30, v[6:9], s[6:7]                   // 00000000341C: DC7C8000 0006061E
	v_mov_b64_e32 v[4:5], s[12:13]                             // 000000003424: 7E08700C
	s_nop 0                                                    // 000000003428: BF800000
	v_mov_b64_e32 v[6:7], s[14:15]                             // 00000000342C: 7E0C700E
	global_store_dwordx4 v30, v[4:7], s[6:7] offset:16         // 000000003430: DC7C8010 0006041E
	global_store_dwordx4 v30, v[4:7], s[6:7] offset:32         // 000000003438: DC7C8020 0006041E
	global_store_dwordx4 v30, v[4:7], s[6:7] offset:48         // 000000003440: DC7C8030 0006041E
	s_and_saveexec_b64 s[6:7], s[2:3]                          // 000000003448: BE862002
	s_cbranch_execz 83                                         // 00000000344C: BF880053 <print+0x159c>
	v_mov_b32_e32 v14, 0                                       // 000000003450: 7E1C0280
	global_load_dwordx2 v[18:19], v14, s[8:9] offset:32 sc0 sc1// 000000003454: DE558020 1208000E
	global_load_dwordx2 v[4:5], v14, s[8:9] offset:40          // 00000000345C: DC548028 0408000E
	v_mov_b32_e32 v16, s4                                      // 000000003464: 7E200204
	v_mov_b32_e32 v17, s5                                      // 000000003468: 7E220205
	s_waitcnt vmcnt(0)                                         // 00000000346C: BF8C0F70
	v_readfirstlane_b32 s10, v4                                // 000000003470: 7E140504
	v_readfirstlane_b32 s11, v5                                // 000000003474: 7E160505
	s_and_b64 s[10:11], s[10:11], s[4:5]                       // 000000003478: 868A040A
	s_mul_i32 s11, s11, 24                                     // 00000000347C: 920B980B
	s_mul_hi_u32 s12, s10, 24                                  // 000000003480: 960C980A
	s_mul_i32 s10, s10, 24                                     // 000000003484: 920A980A
	s_add_i32 s11, s12, s11                                    // 000000003488: 810B0B0C
	v_lshl_add_u64 v[8:9], v[10:11], 0, s[10:11]               // 00000000348C: D2080008 0029010A
	global_store_dwordx2 v[8:9], v[18:19], off                 // 000000003494: DC748000 007F1208
	buffer_wbl2 sc0 sc1                                        // 00000000349C: E0A0C000 00000000
	s_waitcnt vmcnt(0)                                         // 0000000034A4: BF8C0F70
	global_atomic_cmpswap_x2 v[6:7], v14, v[16:19], s[8:9] offset:32 sc0 sc1// 0000000034A8: DF858020 0608100E
	s_waitcnt vmcnt(0)                                         // 0000000034B0: BF8C0F70
	v_cmp_ne_u64_e32 vcc, v[6:7], v[18:19]                     // 0000000034B4: 7DDA2506
	s_and_saveexec_b64 s[10:11], vcc                           // 0000000034B8: BE8A206A
	s_cbranch_execz 17                                         // 0000000034BC: BF880011 <print+0x1504>
	s_mov_b64 s[12:13], 0                                      // 0000000034C0: BE8C0180
	s_sleep 1                                                  // 0000000034C4: BF8E0001
	global_store_dwordx2 v[8:9], v[6:7], off                   // 0000000034C8: DC748000 007F0608
	v_mov_b32_e32 v4, s4                                       // 0000000034D0: 7E080204
	v_mov_b32_e32 v5, s5                                       // 0000000034D4: 7E0A0205
	buffer_wbl2 sc0 sc1                                        // 0000000034D8: E0A0C000 00000000
	s_waitcnt vmcnt(0)                                         // 0000000034E0: BF8C0F70
	global_atomic_cmpswap_x2 v[4:5], v14, v[4:7], s[8:9] offset:32 sc0 sc1// 0000000034E4: DF858020 0408040E
	s_waitcnt vmcnt(0)                                         // 0000000034EC: BF8C0F70
	v_cmp_eq_u64_e32 vcc, v[4:5], v[6:7]                       // 0000000034F0: 7DD40D04
	s_or_b64 s[12:13], vcc, s[12:13]                           // 0000000034F4: 878C0C6A
	v_mov_b64_e32 v[6:7], v[4:5]                               // 0000000034F8: 7E0C7104
	s_andn2_b64 exec, exec, s[12:13]                           // 0000000034FC: 89FE0C7E
	s_cbranch_execnz 65520                                     // 000000003500: BF89FFF0 <print+0x14c4>
	s_or_b64 exec, exec, s[10:11]                              // 000000003504: 87FE0A7E
	v_mov_b32_e32 v7, 0                                        // 000000003508: 7E0E0280
	global_load_dwordx2 v[4:5], v7, s[8:9] offset:16           // 00000000350C: DC548010 04080007
	s_mov_b64 s[10:11], exec                                   // 000000003514: BE8A017E
	v_mbcnt_lo_u32_b32 v6, s10, 0                              // 000000003518: D28C0006 0001000A
	v_mbcnt_hi_u32_b32 v6, s11, v6                             // 000000003520: D28D0006 00020C0B
	v_cmp_eq_u32_e32 vcc, 0, v6                                // 000000003528: 7D940C80
	s_and_saveexec_b64 s[12:13], vcc                           // 00000000352C: BE8C206A
	s_cbranch_execz 7                                          // 000000003530: BF880007 <print+0x1550>
	s_bcnt1_i32_b64 s10, s[10:11]                              // 000000003534: BE8A0D0A
	v_mov_b32_e32 v6, s10                                      // 000000003538: 7E0C020A
	buffer_wbl2 sc0 sc1                                        // 00000000353C: E0A0C000 00000000
	s_waitcnt vmcnt(0)                                         // 000000003544: BF8C0F70
	global_atomic_add_x2 v[4:5], v[6:7], off offset:8 sc1      // 000000003548: DF888008 007F0604
	s_or_b64 exec, exec, s[12:13]                              // 000000003550: 87FE0C7E
	s_waitcnt vmcnt(0)                                         // 000000003554: BF8C0F70
	global_load_dwordx2 v[6:7], v[4:5], off offset:16          // 000000003558: DC548010 067F0004
	s_waitcnt vmcnt(0)                                         // 000000003560: BF8C0F70
	v_cmp_eq_u64_e32 vcc, 0, v[6:7]                            // 000000003564: 7DD40C80
	s_cbranch_vccnz 12                                         // 000000003568: BF87000C <print+0x159c>
	global_load_dword v4, v[4:5], off offset:24                // 00000000356C: DC508018 047F0004
	v_mov_b32_e32 v5, 0                                        // 000000003574: 7E0A0280
	s_waitcnt vmcnt(0)                                         // 000000003578: BF8C0F70
	v_readfirstlane_b32 s10, v4                                // 00000000357C: 7E140504
	s_and_b32 m0, s10, 0xffffff                                // 000000003580: 867CFF0A 00FFFFFF
	buffer_wbl2 sc0 sc1                                        // 000000003588: E0A0C000 00000000
	global_store_dwordx2 v[6:7], v[4:5], off sc0 sc1           // 000000003590: DE758000 007F0406
	s_sendmsg sendmsg(MSG_INTERRUPT)                           // 000000003598: BF900001
	s_or_b64 exec, exec, s[6:7]                                // 00000000359C: 87FE067E
	v_lshl_add_u64 v[4:5], v[12:13], 0, v[30:31]               // 0000000035A0: D2080004 0479010C
	s_branch 8                                                 // 0000000035A8: BF820008 <print+0x15cc>
	s_or_b64 exec, exec, s[6:7]                                // 0000000035AC: 87FE067E
	v_readfirstlane_b32 s6, v6                                 // 0000000035B0: 7E0C0506
	s_cmp_eq_u32 s6, 0                                         // 0000000035B4: BF068006
	s_cbranch_scc1 3                                           // 0000000035B8: BF850003 <print+0x15c8>
	s_sleep 1                                                  // 0000000035BC: BF8E0001
	s_cbranch_execnz 2                                         // 0000000035C0: BF890002 <print+0x15cc>
	s_branch 11                                                // 0000000035C4: BF82000B <print+0x15f4>
	s_branch 10                                                // 0000000035C8: BF82000A <print+0x15f4>
	v_mov_b32_e32 v6, 1                                        // 0000000035CC: 7E0C0281
	s_and_saveexec_b64 s[6:7], s[2:3]                          // 0000000035D0: BE862002
	s_cbranch_execz 65525                                      // 0000000035D4: BF88FFF5 <print+0x15ac>
	global_load_dword v6, v[0:1], off offset:20 sc0 sc1        // 0000000035D8: DE518014 067F0000
	s_waitcnt vmcnt(0)                                         // 0000000035E0: BF8C0F70
	buffer_inv sc0 sc1                                         // 0000000035E4: E0A4C000 00000000
	v_and_b32_e32 v6, 1, v6                                    // 0000000035EC: 260C0C81
	s_branch 65518                                             // 0000000035F0: BF82FFEE <print+0x15ac>
	global_load_dwordx2 v[4:5], v[4:5], off                    // 0000000035F4: DC548000 047F0004
	s_and_saveexec_b64 s[6:7], s[2:3]                          // 0000000035FC: BE862002
	s_cbranch_execz 55                                         // 000000003600: BF880037 <print+0x16e0>
	v_mov_b32_e32 v10, 0                                       // 000000003604: 7E140280
	global_load_dwordx2 v[0:1], v10, s[8:9] offset:40          // 000000003608: DC548028 0008000A
	global_load_dwordx2 v[14:15], v10, s[8:9] offset:24 sc0 sc1// 000000003610: DE558018 0E08000A
	global_load_dwordx2 v[6:7], v10, s[8:9]                    // 000000003618: DC548000 0608000A
	s_waitcnt vmcnt(2)                                         // 000000003620: BF8C0F72
	v_readfirstlane_b32 s10, v0                                // 000000003624: 7E140500
	v_readfirstlane_b32 s11, v1                                // 000000003628: 7E160501
	s_add_u32 s12, s10, 1                                      // 00000000362C: 800C810A
	s_addc_u32 s13, s11, 0                                     // 000000003630: 820D800B
	s_add_u32 s2, s12, s4                                      // 000000003634: 8002040C
	s_addc_u32 s3, s13, s5                                     // 000000003638: 8203050D
	s_cmp_eq_u64 s[2:3], 0                                     // 00000000363C: BF128002
	s_cselect_b32 s3, s13, s3                                  // 000000003640: 8503030D
	s_cselect_b32 s2, s12, s2                                  // 000000003644: 8502020C
	s_and_b64 s[4:5], s[2:3], s[10:11]                         // 000000003648: 86840A02
	s_mul_i32 s5, s5, 24                                       // 00000000364C: 92059805
	s_mul_hi_u32 s10, s4, 24                                   // 000000003650: 960A9804
	s_mul_i32 s4, s4, 24                                       // 000000003654: 92049804
	s_add_i32 s5, s10, s5                                      // 000000003658: 8105050A
	s_waitcnt vmcnt(0)                                         // 00000000365C: BF8C0F70
	v_lshl_add_u64 v[0:1], v[6:7], 0, s[4:5]                   // 000000003660: D2080000 00110106
	v_mov_b32_e32 v12, s2                                      // 000000003668: 7E180202
	global_store_dwordx2 v[0:1], v[14:15], off                 // 00000000366C: DC748000 007F0E00
	v_mov_b32_e32 v13, s3                                      // 000000003674: 7E1A0203
	buffer_wbl2 sc0 sc1                                        // 000000003678: E0A0C000 00000000
	s_waitcnt vmcnt(0)                                         // 000000003680: BF8C0F70
	global_atomic_cmpswap_x2 v[8:9], v10, v[12:15], s[8:9] offset:24 sc0 sc1// 000000003684: DF858018 08080C0A
	s_mov_b64 s[4:5], 0                                        // 00000000368C: BE840180
	s_waitcnt vmcnt(0)                                         // 000000003690: BF8C0F70
	v_cmp_ne_u64_e32 vcc, v[8:9], v[14:15]                     // 000000003694: 7DDA1D08
	s_and_b64 exec, exec, vcc                                  // 000000003698: 86FE6A7E
	s_cbranch_execz 16                                         // 00000000369C: BF880010 <print+0x16e0>
	s_sleep 1                                                  // 0000000036A0: BF8E0001
	global_store_dwordx2 v[0:1], v[8:9], off                   // 0000000036A4: DC748000 007F0800
	v_mov_b32_e32 v6, s2                                       // 0000000036AC: 7E0C0202
	v_mov_b32_e32 v7, s3                                       // 0000000036B0: 7E0E0203
	buffer_wbl2 sc0 sc1                                        // 0000000036B4: E0A0C000 00000000
	s_waitcnt vmcnt(0)                                         // 0000000036BC: BF8C0F70
	global_atomic_cmpswap_x2 v[6:7], v10, v[6:9], s[8:9] offset:24 sc0 sc1// 0000000036C0: DF858018 0608060A
	s_waitcnt vmcnt(0)                                         // 0000000036C8: BF8C0F70
	v_cmp_eq_u64_e32 vcc, v[6:7], v[8:9]                       // 0000000036CC: 7DD41106
	s_or_b64 s[4:5], vcc, s[4:5]                               // 0000000036D0: 8784046A
	v_mov_b64_e32 v[8:9], v[6:7]                               // 0000000036D4: 7E107106
	s_andn2_b64 exec, exec, s[4:5]                             // 0000000036D8: 89FE047E
	s_cbranch_execnz 65520                                     // 0000000036DC: BF89FFF0 <print+0x16a0>
	s_or_b64 exec, exec, s[6:7]                                // 0000000036E0: 87FE067E
	s_load_dwordx4 s[4:7], s[0:1], 0x8                         // 0000000036E4: C00A0100 00000008
	s_mov_b64 s[2:3], 0                                        // 0000000036EC: BE820180
	s_waitcnt lgkmcnt(0)                                       // 0000000036F0: BF8CC07F
	s_cmp_eq_u64 s[4:5], 0                                     // 0000000036F4: BF128004
	s_cbranch_scc1 15                                          // 0000000036F8: BF85000F <print+0x1738>
	s_add_u32 s0, s4, -1                                       // 0000000036FC: 8000C104
	s_addc_u32 s1, s5, -1                                      // 000000003700: 8201C105
	v_mov_b32_e32 v0, 0                                        // 000000003704: 7E000280
	global_load_ubyte v1, v0, s[0:1] offset:1                  // 000000003708: DC408001 01000000
	s_add_u32 s2, s0, 1                                        // 000000003710: 80028100
	s_addc_u32 s3, s1, 0                                       // 000000003714: 82038001
	s_mov_b64 s[0:1], s[2:3]                                   // 000000003718: BE800102
	s_waitcnt vmcnt(0)                                         // 00000000371C: BF8C0F70
	v_cmp_ne_u32_e32 vcc, 0, v1                                // 000000003720: 7D9A0280
	s_cbranch_vccnz 65528                                      // 000000003724: BF87FFF8 <print+0x1708>
	s_sub_u32 s0, s2, s4                                       // 000000003728: 80800402
	s_subb_u32 s1, s3, s5                                      // 00000000372C: 82810503
	s_add_u32 s2, s0, 1                                        // 000000003730: 80028100
	s_addc_u32 s3, s1, 0                                       // 000000003734: 82038001
	s_cmp_lg_u64 s[4:5], 0                                     // 000000003738: BF138004
	s_cbranch_scc0 552                                         // 00000000373C: BF840228 <print+0x1fe0>
	s_waitcnt vmcnt(0)                                         // 000000003740: BF8C0F70
	v_and_b32_e32 v0, 2, v4                                    // 000000003744: 26000882
	v_mov_b32_e32 v33, 0                                       // 000000003748: 7E420280
	v_and_b32_e32 v6, -3, v4                                   // 00000000374C: 260C08C3
	v_mov_b32_e32 v7, v5                                       // 000000003750: 7E0E0305
	v_mov_b32_e32 v12, 2                                       // 000000003754: 7E180282
	v_mov_b32_e32 v13, 1                                       // 000000003758: 7E1A0281
	s_branch 7                                                 // 00000000375C: BF820007 <print+0x177c>
	s_or_b64 exec, exec, s[14:15]                              // 000000003760: 87FE0E7E
	s_sub_u32 s2, s2, s10                                      // 000000003764: 80820A02
	s_subb_u32 s3, s3, s11                                     // 000000003768: 82830B03
	s_add_u32 s4, s4, s10                                      // 00000000376C: 80040A04
	s_addc_u32 s5, s5, s11                                     // 000000003770: 82050B05
	s_cmp_lg_u64 s[2:3], 0                                     // 000000003774: BF138002
	s_cbranch_scc0 536                                         // 000000003778: BF840218 <print+0x1fdc>
	v_cmp_lt_u64_e64 s[0:1], s[2:3], 56                        // 00000000377C: D0E90000 00017002
	s_and_b64 s[0:1], s[0:1], exec                             // 000000003784: 86807E00
	s_cselect_b32 s11, s3, 0                                   // 000000003788: 850B8003
	s_cselect_b32 s10, s2, 56                                  // 00000000378C: 850AB802
	v_cmp_gt_u64_e64 s[12:13], s[2:3], 7                       // 000000003790: D0EC000C 00010E02
	s_add_u32 s0, s4, 8                                        // 000000003798: 80008804
	s_addc_u32 s1, s5, 0                                       // 00000000379C: 82018005
	s_and_b64 vcc, exec, s[12:13]                              // 0000000037A0: 86EA0C7E
	s_cbranch_vccnz 22                                         // 0000000037A4: BF870016 <print+0x1800>
	s_cmp_eq_u64 s[2:3], 0                                     // 0000000037A8: BF128002
	s_cbranch_scc1 22                                          // 0000000037AC: BF850016 <print+0x1808>
	s_lshl_b64 s[0:1], s[10:11], 3                             // 0000000037B0: 8E80830A
	s_mov_b64 s[12:13], 0                                      // 0000000037B4: BE8C0180
	v_mov_b64_e32 v[8:9], 0                                    // 0000000037B8: 7E107080
	s_mov_b64 s[14:15], s[4:5]                                 // 0000000037BC: BE8E0104
	global_load_ubyte v1, v33, s[14:15]                        // 0000000037C0: DC408000 010E0021
	s_waitcnt vmcnt(0)                                         // 0000000037C8: BF8C0F70
	v_and_b32_e32 v32, 0xffff, v1                              // 0000000037CC: 264002FF 0000FFFF
	v_lshlrev_b64 v[10:11], s12, v[32:33]                      // 0000000037D4: D28F000A 0002400C
	s_add_u32 s12, s12, 8                                      // 0000000037DC: 800C880C
	s_addc_u32 s13, s13, 0                                     // 0000000037E0: 820D800D
	s_add_u32 s14, s14, 1                                      // 0000000037E4: 800E810E
	s_addc_u32 s15, s15, 0                                     // 0000000037E8: 820F800F
	v_or_b32_e32 v8, v10, v8                                   // 0000000037EC: 2810110A
	s_cmp_lg_u32 s0, s12                                       // 0000000037F0: BF070C00
	v_or_b32_e32 v9, v11, v9                                   // 0000000037F4: 2812130B
	s_cbranch_scc1 65521                                       // 0000000037F8: BF85FFF1 <print+0x17c0>
	s_branch 3                                                 // 0000000037FC: BF820003 <print+0x180c>
	s_mov_b32 s16, 0                                           // 000000003800: BE900080
	s_branch 4                                                 // 000000003804: BF820004 <print+0x1818>
	v_mov_b64_e32 v[8:9], 0                                    // 000000003808: 7E107080
	s_mov_b64 s[0:1], s[4:5]                                   // 00000000380C: BE800104
	s_mov_b32 s16, 0                                           // 000000003810: BE900080
	s_cbranch_execnz 3                                         // 000000003814: BF890003 <print+0x1824>
	global_load_dwordx2 v[8:9], v33, s[4:5]                    // 000000003818: DC548000 08040021
	s_add_i32 s16, s10, -8                                     // 000000003820: 8110C80A
	s_add_u32 s12, s0, 8                                       // 000000003824: 800C8800
	s_addc_u32 s13, s1, 0                                      // 000000003828: 820D8001
	s_cmp_gt_u32 s16, 7                                        // 00000000382C: BF088710
	s_cbranch_scc1 23                                          // 000000003830: BF850017 <print+0x1890>
	s_cmp_eq_u32 s16, 0                                        // 000000003834: BF068010
	s_cbranch_scc1 23                                          // 000000003838: BF850017 <print+0x1898>
	s_mov_b64 s[12:13], 0                                      // 00000000383C: BE8C0180
	v_mov_b64_e32 v[14:15], 0                                  // 000000003840: 7E1C7080
	s_mov_b64 s[14:15], 0                                      // 000000003844: BE8E0180
	s_add_u32 s18, s0, s14                                     // 000000003848: 80120E00
	s_addc_u32 s19, s1, s15                                    // 00000000384C: 82130F01
	global_load_ubyte v1, v33, s[18:19]                        // 000000003850: DC408000 01120021
	s_add_u32 s14, s14, 1                                      // 000000003858: 800E810E
	s_addc_u32 s15, s15, 0                                     // 00000000385C: 820F800F
	s_waitcnt vmcnt(0)                                         // 000000003860: BF8C0F70
	v_and_b32_e32 v32, 0xffff, v1                              // 000000003864: 264002FF 0000FFFF
	v_lshlrev_b64 v[10:11], s12, v[32:33]                      // 00000000386C: D28F000A 0002400C
	s_add_u32 s12, s12, 8                                      // 000000003874: 800C880C
	s_addc_u32 s13, s13, 0                                     // 000000003878: 820D800D
	v_or_b32_e32 v14, v10, v14                                 // 00000000387C: 281C1D0A
	s_cmp_lg_u32 s16, s14                                      // 000000003880: BF070E10
	v_or_b32_e32 v15, v11, v15                                 // 000000003884: 281E1F0B
	s_cbranch_scc1 65519                                       // 000000003888: BF85FFEF <print+0x1848>
	s_branch 3                                                 // 00000000388C: BF820003 <print+0x189c>
	s_mov_b32 s17, 0                                           // 000000003890: BE910080
	s_branch 4                                                 // 000000003894: BF820004 <print+0x18a8>
	v_mov_b64_e32 v[14:15], 0                                  // 000000003898: 7E1C7080
	s_mov_b64 s[12:13], s[0:1]                                 // 00000000389C: BE8C0100
	s_mov_b32 s17, 0                                           // 0000000038A0: BE910080
	s_cbranch_execnz 3                                         // 0000000038A4: BF890003 <print+0x18b4>
	global_load_dwordx2 v[14:15], v33, s[0:1]                  // 0000000038A8: DC548000 0E000021
	s_add_i32 s17, s16, -8                                     // 0000000038B0: 8111C810
	s_add_u32 s0, s12, 8                                       // 0000000038B4: 8000880C
	s_addc_u32 s1, s13, 0                                      // 0000000038B8: 8201800D
	s_cmp_gt_u32 s17, 7                                        // 0000000038BC: BF088711
	s_cbranch_scc1 23                                          // 0000000038C0: BF850017 <print+0x1920>
	s_cmp_eq_u32 s17, 0                                        // 0000000038C4: BF068011
	s_cbranch_scc1 23                                          // 0000000038C8: BF850017 <print+0x1928>
	s_mov_b64 s[0:1], 0                                        // 0000000038CC: BE800180
	v_mov_b64_e32 v[16:17], 0                                  // 0000000038D0: 7E207080
	s_mov_b64 s[14:15], 0                                      // 0000000038D4: BE8E0180
	s_add_u32 s18, s12, s14                                    // 0000000038D8: 80120E0C
	s_addc_u32 s19, s13, s15                                   // 0000000038DC: 82130F0D
	global_load_ubyte v1, v33, s[18:19]                        // 0000000038E0: DC408000 01120021
	s_add_u32 s14, s14, 1                                      // 0000000038E8: 800E810E
	s_addc_u32 s15, s15, 0                                     // 0000000038EC: 820F800F
	s_waitcnt vmcnt(0)                                         // 0000000038F0: BF8C0F70
	v_and_b32_e32 v32, 0xffff, v1                              // 0000000038F4: 264002FF 0000FFFF
	v_lshlrev_b64 v[10:11], s0, v[32:33]                       // 0000000038FC: D28F000A 00024000
	s_add_u32 s0, s0, 8                                        // 000000003904: 80008800
	s_addc_u32 s1, s1, 0                                       // 000000003908: 82018001
	v_or_b32_e32 v16, v10, v16                                 // 00000000390C: 2820210A
	s_cmp_lg_u32 s17, s14                                      // 000000003910: BF070E11
	v_or_b32_e32 v17, v11, v17                                 // 000000003914: 2822230B
	s_cbranch_scc1 65519                                       // 000000003918: BF85FFEF <print+0x18d8>
	s_branch 3                                                 // 00000000391C: BF820003 <print+0x192c>
	s_mov_b32 s16, 0                                           // 000000003920: BE900080
	s_branch 4                                                 // 000000003924: BF820004 <print+0x1938>
	v_mov_b64_e32 v[16:17], 0                                  // 000000003928: 7E207080
	s_mov_b64 s[0:1], s[12:13]                                 // 00000000392C: BE80010C
	s_mov_b32 s16, 0                                           // 000000003930: BE900080
	s_cbranch_execnz 3                                         // 000000003934: BF890003 <print+0x1944>
	global_load_dwordx2 v[16:17], v33, s[12:13]                // 000000003938: DC548000 100C0021
	s_add_i32 s16, s17, -8                                     // 000000003940: 8110C811
	s_add_u32 s12, s0, 8                                       // 000000003944: 800C8800
	s_addc_u32 s13, s1, 0                                      // 000000003948: 820D8001
	s_cmp_gt_u32 s16, 7                                        // 00000000394C: BF088710
	s_cbranch_scc1 23                                          // 000000003950: BF850017 <print+0x19b0>
	s_cmp_eq_u32 s16, 0                                        // 000000003954: BF068010
	s_cbranch_scc1 23                                          // 000000003958: BF850017 <print+0x19b8>
	s_mov_b64 s[12:13], 0                                      // 00000000395C: BE8C0180
	v_mov_b64_e32 v[18:19], 0                                  // 000000003960: 7E247080
	s_mov_b64 s[14:15], 0                                      // 000000003964: BE8E0180
	s_add_u32 s18, s0, s14                                     // 000000003968: 80120E00
	s_addc_u32 s19, s1, s15                                    // 00000000396C: 82130F01
	global_load_ubyte v1, v33, s[18:19]                        // 000000003970: DC408000 01120021
	s_add_u32 s14, s14, 1                                      // 000000003978: 800E810E
	s_addc_u32 s15, s15, 0                                     // 00000000397C: 820F800F
	s_waitcnt vmcnt(0)                                         // 000000003980: BF8C0F70
	v_and_b32_e32 v32, 0xffff, v1                              // 000000003984: 264002FF 0000FFFF
	v_lshlrev_b64 v[10:11], s12, v[32:33]                      // 00000000398C: D28F000A 0002400C
	s_add_u32 s12, s12, 8                                      // 000000003994: 800C880C
	s_addc_u32 s13, s13, 0                                     // 000000003998: 820D800D
	v_or_b32_e32 v18, v10, v18                                 // 00000000399C: 2824250A
	s_cmp_lg_u32 s16, s14                                      // 0000000039A0: BF070E10
	v_or_b32_e32 v19, v11, v19                                 // 0000000039A4: 2826270B
	s_cbranch_scc1 65519                                       // 0000000039A8: BF85FFEF <print+0x1968>
	s_branch 3                                                 // 0000000039AC: BF820003 <print+0x19bc>
	s_mov_b32 s17, 0                                           // 0000000039B0: BE910080
	s_branch 4                                                 // 0000000039B4: BF820004 <print+0x19c8>
	v_mov_b64_e32 v[18:19], 0                                  // 0000000039B8: 7E247080
	s_mov_b64 s[12:13], s[0:1]                                 // 0000000039BC: BE8C0100
	s_mov_b32 s17, 0                                           // 0000000039C0: BE910080
	s_cbranch_execnz 3                                         // 0000000039C4: BF890003 <print+0x19d4>
	global_load_dwordx2 v[18:19], v33, s[0:1]                  // 0000000039C8: DC548000 12000021
	s_add_i32 s17, s16, -8                                     // 0000000039D0: 8111C810
	s_add_u32 s0, s12, 8                                       // 0000000039D4: 8000880C
	s_addc_u32 s1, s13, 0                                      // 0000000039D8: 8201800D
	s_cmp_gt_u32 s17, 7                                        // 0000000039DC: BF088711
	s_cbranch_scc1 23                                          // 0000000039E0: BF850017 <print+0x1a40>
	s_cmp_eq_u32 s17, 0                                        // 0000000039E4: BF068011
	s_cbranch_scc1 23                                          // 0000000039E8: BF850017 <print+0x1a48>
	s_mov_b64 s[0:1], 0                                        // 0000000039EC: BE800180
	v_mov_b64_e32 v[20:21], 0                                  // 0000000039F0: 7E287080
	s_mov_b64 s[14:15], 0                                      // 0000000039F4: BE8E0180
	s_add_u32 s18, s12, s14                                    // 0000000039F8: 80120E0C
	s_addc_u32 s19, s13, s15                                   // 0000000039FC: 82130F0D
	global_load_ubyte v1, v33, s[18:19]                        // 000000003A00: DC408000 01120021
	s_add_u32 s14, s14, 1                                      // 000000003A08: 800E810E
	s_addc_u32 s15, s15, 0                                     // 000000003A0C: 820F800F
	s_waitcnt vmcnt(0)                                         // 000000003A10: BF8C0F70
	v_and_b32_e32 v32, 0xffff, v1                              // 000000003A14: 264002FF 0000FFFF
	v_lshlrev_b64 v[10:11], s0, v[32:33]                       // 000000003A1C: D28F000A 00024000
	s_add_u32 s0, s0, 8                                        // 000000003A24: 80008800
	s_addc_u32 s1, s1, 0                                       // 000000003A28: 82018001
	v_or_b32_e32 v20, v10, v20                                 // 000000003A2C: 2828290A
	s_cmp_lg_u32 s17, s14                                      // 000000003A30: BF070E11
	v_or_b32_e32 v21, v11, v21                                 // 000000003A34: 282A2B0B
	s_cbranch_scc1 65519                                       // 000000003A38: BF85FFEF <print+0x19f8>
	s_branch 3                                                 // 000000003A3C: BF820003 <print+0x1a4c>
	s_mov_b32 s16, 0                                           // 000000003A40: BE900080
	s_branch 4                                                 // 000000003A44: BF820004 <print+0x1a58>
	v_mov_b64_e32 v[20:21], 0                                  // 000000003A48: 7E287080
	s_mov_b64 s[0:1], s[12:13]                                 // 000000003A4C: BE80010C
	s_mov_b32 s16, 0                                           // 000000003A50: BE900080
	s_cbranch_execnz 3                                         // 000000003A54: BF890003 <print+0x1a64>
	global_load_dwordx2 v[20:21], v33, s[12:13]                // 000000003A58: DC548000 140C0021
	s_add_i32 s16, s17, -8                                     // 000000003A60: 8110C811
	s_add_u32 s12, s0, 8                                       // 000000003A64: 800C8800
	s_addc_u32 s13, s1, 0                                      // 000000003A68: 820D8001
	s_cmp_gt_u32 s16, 7                                        // 000000003A6C: BF088710
	s_cbranch_scc1 23                                          // 000000003A70: BF850017 <print+0x1ad0>
	s_cmp_eq_u32 s16, 0                                        // 000000003A74: BF068010
	s_cbranch_scc1 23                                          // 000000003A78: BF850017 <print+0x1ad8>
	s_mov_b64 s[12:13], 0                                      // 000000003A7C: BE8C0180
	v_mov_b64_e32 v[22:23], 0                                  // 000000003A80: 7E2C7080
	s_mov_b64 s[14:15], 0                                      // 000000003A84: BE8E0180
	s_add_u32 s18, s0, s14                                     // 000000003A88: 80120E00
	s_addc_u32 s19, s1, s15                                    // 000000003A8C: 82130F01
	global_load_ubyte v1, v33, s[18:19]                        // 000000003A90: DC408000 01120021
	s_add_u32 s14, s14, 1                                      // 000000003A98: 800E810E
	s_addc_u32 s15, s15, 0                                     // 000000003A9C: 820F800F
	s_waitcnt vmcnt(0)                                         // 000000003AA0: BF8C0F70
	v_and_b32_e32 v32, 0xffff, v1                              // 000000003AA4: 264002FF 0000FFFF
	v_lshlrev_b64 v[10:11], s12, v[32:33]                      // 000000003AAC: D28F000A 0002400C
	s_add_u32 s12, s12, 8                                      // 000000003AB4: 800C880C
	s_addc_u32 s13, s13, 0                                     // 000000003AB8: 820D800D
	v_or_b32_e32 v22, v10, v22                                 // 000000003ABC: 282C2D0A
	s_cmp_lg_u32 s16, s14                                      // 000000003AC0: BF070E10
	v_or_b32_e32 v23, v11, v23                                 // 000000003AC4: 282E2F0B
	s_cbranch_scc1 65519                                       // 000000003AC8: BF85FFEF <print+0x1a88>
	s_branch 3                                                 // 000000003ACC: BF820003 <print+0x1adc>
	s_mov_b32 s17, 0                                           // 000000003AD0: BE910080
	s_branch 4                                                 // 000000003AD4: BF820004 <print+0x1ae8>
	v_mov_b64_e32 v[22:23], 0                                  // 000000003AD8: 7E2C7080
	s_mov_b64 s[12:13], s[0:1]                                 // 000000003ADC: BE8C0100
	s_mov_b32 s17, 0                                           // 000000003AE0: BE910080
	s_cbranch_execnz 3                                         // 000000003AE4: BF890003 <print+0x1af4>
	global_load_dwordx2 v[22:23], v33, s[0:1]                  // 000000003AE8: DC548000 16000021
	s_add_i32 s17, s16, -8                                     // 000000003AF0: 8111C810
	s_cmp_gt_u32 s17, 7                                        // 000000003AF4: BF088711
	s_cbranch_scc1 22                                          // 000000003AF8: BF850016 <print+0x1b54>
	s_cmp_eq_u32 s17, 0                                        // 000000003AFC: BF068011
	s_cbranch_scc1 21                                          // 000000003B00: BF850015 <print+0x1b58>
	s_mov_b64 s[0:1], 0                                        // 000000003B04: BE800180
	v_mov_b64_e32 v[24:25], 0                                  // 000000003B08: 7E307080
	s_mov_b64 s[14:15], s[12:13]                               // 000000003B0C: BE8E010C
	global_load_ubyte v1, v33, s[14:15]                        // 000000003B10: DC408000 010E0021
	s_add_i32 s17, s17, -1                                     // 000000003B18: 8111C111
	s_waitcnt vmcnt(0)                                         // 000000003B1C: BF8C0F70
	v_and_b32_e32 v32, 0xffff, v1                              // 000000003B20: 264002FF 0000FFFF
	v_lshlrev_b64 v[10:11], s0, v[32:33]                       // 000000003B28: D28F000A 00024000
	s_add_u32 s0, s0, 8                                        // 000000003B30: 80008800
	s_addc_u32 s1, s1, 0                                       // 000000003B34: 82018001
	s_add_u32 s14, s14, 1                                      // 000000003B38: 800E810E
	s_addc_u32 s15, s15, 0                                     // 000000003B3C: 820F800F
	v_or_b32_e32 v24, v10, v24                                 // 000000003B40: 2830310A
	s_cmp_lg_u32 s17, 0                                        // 000000003B44: BF078011
	v_or_b32_e32 v25, v11, v25                                 // 000000003B48: 2832330B
	s_cbranch_scc1 65520                                       // 000000003B4C: BF85FFF0 <print+0x1b10>
	s_branch 2                                                 // 000000003B50: BF820002 <print+0x1b5c>
	s_branch 2                                                 // 000000003B54: BF820002 <print+0x1b60>
	v_mov_b64_e32 v[24:25], 0                                  // 000000003B58: 7E307080
	s_cbranch_execnz 2                                         // 000000003B5C: BF890002 <print+0x1b68>
	global_load_dwordx2 v[24:25], v33, s[12:13]                // 000000003B60: DC548000 180C0021
	v_readfirstlane_b32 s0, v36                                // 000000003B68: 7E000524
	v_mov_b64_e32 v[10:11], 0                                  // 000000003B6C: 7E147080
	s_nop 0                                                    // 000000003B70: BF800000
	v_cmp_eq_u32_e64 s[0:1], s0, v36                           // 000000003B74: D0CA0000 00024800
	s_and_saveexec_b64 s[12:13], s[0:1]                        // 000000003B7C: BE8C2000
	s_cbranch_execz 64                                         // 000000003B80: BF880040 <print+0x1c84>
	global_load_dwordx2 v[28:29], v33, s[8:9] offset:24 sc0 sc1// 000000003B84: DE558018 1C080021
	s_waitcnt vmcnt(0)                                         // 000000003B8C: BF8C0F70
	buffer_inv sc0 sc1                                         // 000000003B90: E0A4C000 00000000
	global_load_dwordx2 v[10:11], v33, s[8:9] offset:40        // 000000003B98: DC548028 0A080021
	global_load_dwordx2 v[26:27], v33, s[8:9]                  // 000000003BA0: DC548000 1A080021
	s_waitcnt vmcnt(1)                                         // 000000003BA8: BF8C0F71
	v_and_b32_e32 v1, v10, v28                                 // 000000003BAC: 2602390A
	v_and_b32_e32 v10, v11, v29                                // 000000003BB0: 26143B0B
	v_mul_lo_u32 v10, v10, 24                                  // 000000003BB4: D285000A 0001310A
	v_mul_hi_u32 v11, v1, 24                                   // 000000003BBC: D286000B 00013101
	v_add_u32_e32 v11, v11, v10                                // 000000003BC4: 6816150B
	v_mul_lo_u32 v10, v1, 24                                   // 000000003BC8: D285000A 00013101
	s_waitcnt vmcnt(0)                                         // 000000003BD0: BF8C0F70
	v_lshl_add_u64 v[10:11], v[26:27], 0, v[10:11]             // 000000003BD4: D208000A 0429011A
	global_load_dwordx2 v[26:27], v[10:11], off sc0 sc1        // 000000003BDC: DE558000 1A7F000A
	s_waitcnt vmcnt(0)                                         // 000000003BE4: BF8C0F70
	global_atomic_cmpswap_x2 v[10:11], v33, v[26:29], s[8:9] offset:24 sc0 sc1// 000000003BE8: DF858018 0A081A21
	s_waitcnt vmcnt(0)                                         // 000000003BF0: BF8C0F70
	buffer_inv sc0 sc1                                         // 000000003BF4: E0A4C000 00000000
	v_cmp_ne_u64_e32 vcc, v[10:11], v[28:29]                   // 000000003BFC: 7DDA390A
	s_and_saveexec_b64 s[14:15], vcc                           // 000000003C00: BE8E206A
	s_cbranch_execz 30                                         // 000000003C04: BF88001E <print+0x1c80>
	s_mov_b64 s[16:17], 0                                      // 000000003C08: BE900180
	s_sleep 1                                                  // 000000003C0C: BF8E0001
	global_load_dwordx2 v[26:27], v33, s[8:9] offset:40        // 000000003C10: DC548028 1A080021
	global_load_dwordx2 v[34:35], v33, s[8:9]                  // 000000003C18: DC548000 22080021
	v_mov_b64_e32 v[28:29], v[10:11]                           // 000000003C20: 7E38710A
	s_waitcnt vmcnt(1)                                         // 000000003C24: BF8C0F71
	v_and_b32_e32 v10, v26, v28                                // 000000003C28: 2614391A
	s_waitcnt vmcnt(0)                                         // 000000003C2C: BF8C0F70
	v_mad_u64_u32 v[10:11], s[18:19], v10, 24, v[34:35]        // 000000003C30: D1E8120A 0489310A
	v_and_b32_e32 v1, v27, v29                                 // 000000003C38: 26023B1B
	v_mov_b32_e32 v26, v11                                     // 000000003C3C: 7E34030B
	v_mad_u64_u32 v[26:27], s[18:19], v1, 24, v[26:27]         // 000000003C40: D1E8121A 04693101
	v_mov_b32_e32 v11, v26                                     // 000000003C48: 7E16031A
	global_load_dwordx2 v[26:27], v[10:11], off sc0 sc1        // 000000003C4C: DE558000 1A7F000A
	s_waitcnt vmcnt(0)                                         // 000000003C54: BF8C0F70
	global_atomic_cmpswap_x2 v[10:11], v33, v[26:29], s[8:9] offset:24 sc0 sc1// 000000003C58: DF858018 0A081A21
	s_waitcnt vmcnt(0)                                         // 000000003C60: BF8C0F70
	buffer_inv sc0 sc1                                         // 000000003C64: E0A4C000 00000000
	v_cmp_eq_u64_e32 vcc, v[10:11], v[28:29]                   // 000000003C6C: 7DD4390A
	s_or_b64 s[16:17], vcc, s[16:17]                           // 000000003C70: 8790106A
	s_andn2_b64 exec, exec, s[16:17]                           // 000000003C74: 89FE107E
	s_cbranch_execnz 65508                                     // 000000003C78: BF89FFE4 <print+0x1c0c>
	s_or_b64 exec, exec, s[16:17]                              // 000000003C7C: 87FE107E
	s_or_b64 exec, exec, s[14:15]                              // 000000003C80: 87FE0E7E
	s_or_b64 exec, exec, s[12:13]                              // 000000003C84: 87FE0C7E
	global_load_dwordx2 v[34:35], v33, s[8:9] offset:40        // 000000003C88: DC548028 22080021
	global_load_dwordx4 v[26:29], v33, s[8:9]                  // 000000003C90: DC5C8000 1A080021
	v_readfirstlane_b32 s13, v11                               // 000000003C98: 7E1A050B
	v_readfirstlane_b32 s12, v10                               // 000000003C9C: 7E18050A
	s_mov_b64 s[14:15], exec                                   // 000000003CA0: BE8E017E
	s_waitcnt vmcnt(1)                                         // 000000003CA4: BF8C0F71
	v_readfirstlane_b32 s16, v34                               // 000000003CA8: 7E200522
	v_readfirstlane_b32 s17, v35                               // 000000003CAC: 7E220523
	s_and_b64 s[16:17], s[16:17], s[12:13]                     // 000000003CB0: 86900C10
	s_mul_i32 s18, s17, 24                                     // 000000003CB4: 92129811
	s_mul_hi_u32 s19, s16, 24                                  // 000000003CB8: 96139810
	s_add_i32 s19, s19, s18                                    // 000000003CBC: 81131213
	s_mul_i32 s18, s16, 24                                     // 000000003CC0: 92129810
	s_waitcnt vmcnt(0)                                         // 000000003CC4: BF8C0F70
	v_lshl_add_u64 v[34:35], v[26:27], 0, s[18:19]             // 000000003CC8: D2080022 0049011A
	s_and_saveexec_b64 s[18:19], s[0:1]                        // 000000003CD0: BE922000
	s_cbranch_execz 3                                          // 000000003CD4: BF880003 <print+0x1ce4>
	v_mov_b64_e32 v[10:11], s[14:15]                           // 000000003CD8: 7E14700E
	global_store_dwordx4 v[34:35], v[10:13], off offset:8      // 000000003CDC: DC7C8008 007F0A22
	s_or_b64 exec, exec, s[18:19]                              // 000000003CE4: 87FE127E
	s_lshl_b64 s[14:15], s[16:17], 12                          // 000000003CE8: 8E8E8C10
	v_lshl_add_u64 v[10:11], v[28:29], 0, s[14:15]             // 000000003CEC: D208000A 0039011C
	v_cmp_lt_u64_e64 vcc, s[2:3], 57                           // 000000003CF4: D0E9006A 00017202
	s_lshl_b32 s14, s10, 2                                     // 000000003CFC: 8E0E820A
	s_add_i32 s14, s14, 28                                     // 000000003D00: 810E9C0E
	v_cndmask_b32_e32 v1, 0, v0, vcc                           // 000000003D04: 00020080
	v_and_b32_e32 v6, 0xffffff1f, v6                           // 000000003D08: 260C0CFF FFFFFF1F
	s_and_b32 s14, s14, 0x1e0                                  // 000000003D10: 860EFF0E 000001E0
	v_or_b32_e32 v1, v6, v1                                    // 000000003D18: 28020306
	v_or_b32_e32 v6, s14, v1                                   // 000000003D1C: 280C020E
	v_readfirstlane_b32 s14, v10                               // 000000003D20: 7E1C050A
	v_readfirstlane_b32 s15, v11                               // 000000003D24: 7E1E050B
	s_nop 4                                                    // 000000003D28: BF800004
	global_store_dwordx4 v30, v[6:9], s[14:15]                 // 000000003D2C: DC7C8000 000E061E
	global_store_dwordx4 v30, v[14:17], s[14:15] offset:16     // 000000003D34: DC7C8010 000E0E1E
	global_store_dwordx4 v30, v[18:21], s[14:15] offset:32     // 000000003D3C: DC7C8020 000E121E
	global_store_dwordx4 v30, v[22:25], s[14:15] offset:48     // 000000003D44: DC7C8030 000E161E
	s_and_saveexec_b64 s[14:15], s[0:1]                        // 000000003D4C: BE8E2000
	s_cbranch_execz 80                                         // 000000003D50: BF880050 <print+0x1e94>
	global_load_dwordx2 v[18:19], v33, s[8:9] offset:32 sc0 sc1// 000000003D54: DE558020 12080021
	global_load_dwordx2 v[6:7], v33, s[8:9] offset:40          // 000000003D5C: DC548028 06080021
	v_mov_b32_e32 v16, s12                                     // 000000003D64: 7E20020C
	v_mov_b32_e32 v17, s13                                     // 000000003D68: 7E22020D
	s_waitcnt vmcnt(0)                                         // 000000003D6C: BF8C0F70
	v_readfirstlane_b32 s16, v6                                // 000000003D70: 7E200506
	v_readfirstlane_b32 s17, v7                                // 000000003D74: 7E220507
	s_and_b64 s[16:17], s[16:17], s[12:13]                     // 000000003D78: 86900C10
	s_mul_i32 s17, s17, 24                                     // 000000003D7C: 92119811
	s_mul_hi_u32 s18, s16, 24                                  // 000000003D80: 96129810
	s_mul_i32 s16, s16, 24                                     // 000000003D84: 92109810
	s_add_i32 s17, s18, s17                                    // 000000003D88: 81111112
	v_lshl_add_u64 v[14:15], v[26:27], 0, s[16:17]             // 000000003D8C: D208000E 0041011A
	global_store_dwordx2 v[14:15], v[18:19], off               // 000000003D94: DC748000 007F120E
	buffer_wbl2 sc0 sc1                                        // 000000003D9C: E0A0C000 00000000
	s_waitcnt vmcnt(0)                                         // 000000003DA4: BF8C0F70
	global_atomic_cmpswap_x2 v[8:9], v33, v[16:19], s[8:9] offset:32 sc0 sc1// 000000003DA8: DF858020 08081021
	s_waitcnt vmcnt(0)                                         // 000000003DB0: BF8C0F70
	v_cmp_ne_u64_e32 vcc, v[8:9], v[18:19]                     // 000000003DB4: 7DDA2508
	s_and_saveexec_b64 s[16:17], vcc                           // 000000003DB8: BE90206A
	s_cbranch_execz 17                                         // 000000003DBC: BF880011 <print+0x1e04>
	s_mov_b64 s[18:19], 0                                      // 000000003DC0: BE920180
	s_sleep 1                                                  // 000000003DC4: BF8E0001
	global_store_dwordx2 v[14:15], v[8:9], off                 // 000000003DC8: DC748000 007F080E
	v_mov_b32_e32 v6, s12                                      // 000000003DD0: 7E0C020C
	v_mov_b32_e32 v7, s13                                      // 000000003DD4: 7E0E020D
	buffer_wbl2 sc0 sc1                                        // 000000003DD8: E0A0C000 00000000
	s_waitcnt vmcnt(0)                                         // 000000003DE0: BF8C0F70
	global_atomic_cmpswap_x2 v[6:7], v33, v[6:9], s[8:9] offset:32 sc0 sc1// 000000003DE4: DF858020 06080621
	s_waitcnt vmcnt(0)                                         // 000000003DEC: BF8C0F70
	v_cmp_eq_u64_e32 vcc, v[6:7], v[8:9]                       // 000000003DF0: 7DD41106
	s_or_b64 s[18:19], vcc, s[18:19]                           // 000000003DF4: 8792126A
	v_mov_b64_e32 v[8:9], v[6:7]                               // 000000003DF8: 7E107106
	s_andn2_b64 exec, exec, s[18:19]                           // 000000003DFC: 89FE127E
	s_cbranch_execnz 65520                                     // 000000003E00: BF89FFF0 <print+0x1dc4>
	s_or_b64 exec, exec, s[16:17]                              // 000000003E04: 87FE107E
	global_load_dwordx2 v[6:7], v33, s[8:9] offset:16          // 000000003E08: DC548010 06080021
	s_mov_b64 s[18:19], exec                                   // 000000003E10: BE92017E
	v_mbcnt_lo_u32_b32 v1, s18, 0                              // 000000003E14: D28C0001 00010012
	v_mbcnt_hi_u32_b32 v1, s19, v1                             // 000000003E1C: D28D0001 00020213
	v_cmp_eq_u32_e32 vcc, 0, v1                                // 000000003E24: 7D940280
	s_and_saveexec_b64 s[16:17], vcc                           // 000000003E28: BE90206A
	s_cbranch_execz 7                                          // 000000003E2C: BF880007 <print+0x1e4c>
	s_bcnt1_i32_b64 s18, s[18:19]                              // 000000003E30: BE920D12
	v_mov_b32_e32 v32, s18                                     // 000000003E34: 7E400212
	buffer_wbl2 sc0 sc1                                        // 000000003E38: E0A0C000 00000000
	s_waitcnt vmcnt(0)                                         // 000000003E40: BF8C0F70
	global_atomic_add_x2 v[6:7], v[32:33], off offset:8 sc1    // 000000003E44: DF888008 007F2006
	s_or_b64 exec, exec, s[16:17]                              // 000000003E4C: 87FE107E
	s_waitcnt vmcnt(0)                                         // 000000003E50: BF8C0F70
	global_load_dwordx2 v[8:9], v[6:7], off offset:16          // 000000003E54: DC548010 087F0006
	s_waitcnt vmcnt(0)                                         // 000000003E5C: BF8C0F70
	v_cmp_eq_u64_e32 vcc, 0, v[8:9]                            // 000000003E60: 7DD41080
	s_cbranch_vccnz 11                                         // 000000003E64: BF87000B <print+0x1e94>
	global_load_dword v32, v[6:7], off offset:24               // 000000003E68: DC508018 207F0006
	s_waitcnt vmcnt(0)                                         // 000000003E70: BF8C0F70
	v_readfirstlane_b32 s16, v32                               // 000000003E74: 7E200520
	s_and_b32 m0, s16, 0xffffff                                // 000000003E78: 867CFF10 00FFFFFF
	buffer_wbl2 sc0 sc1                                        // 000000003E80: E0A0C000 00000000
	global_store_dwordx2 v[8:9], v[32:33], off sc0 sc1         // 000000003E88: DE758000 007F2008
	s_sendmsg sendmsg(MSG_INTERRUPT)                           // 000000003E90: BF900001
	s_or_b64 exec, exec, s[14:15]                              // 000000003E94: 87FE0E7E
	v_mov_b32_e32 v31, v33                                     // 000000003E98: 7E3E0321
	v_lshl_add_u64 v[6:7], v[10:11], 0, v[30:31]               // 000000003E9C: D2080006 0479010A
	s_branch 8                                                 // 000000003EA4: BF820008 <print+0x1ec8>
	s_or_b64 exec, exec, s[14:15]                              // 000000003EA8: 87FE0E7E
	v_readfirstlane_b32 s14, v1                                // 000000003EAC: 7E1C0501
	s_cmp_eq_u32 s14, 0                                        // 000000003EB0: BF06800E
	s_cbranch_scc1 3                                           // 000000003EB4: BF850003 <print+0x1ec4>
	s_sleep 1                                                  // 000000003EB8: BF8E0001
	s_cbranch_execnz 2                                         // 000000003EBC: BF890002 <print+0x1ec8>
	s_branch 11                                                // 000000003EC0: BF82000B <print+0x1ef0>
	s_branch 10                                                // 000000003EC4: BF82000A <print+0x1ef0>
	v_mov_b32_e32 v1, 1                                        // 000000003EC8: 7E020281
	s_and_saveexec_b64 s[14:15], s[0:1]                        // 000000003ECC: BE8E2000
	s_cbranch_execz 65525                                      // 000000003ED0: BF88FFF5 <print+0x1ea8>
	global_load_dword v1, v[34:35], off offset:20 sc0 sc1      // 000000003ED4: DE518014 017F0022
	s_waitcnt vmcnt(0)                                         // 000000003EDC: BF8C0F70
	buffer_inv sc0 sc1                                         // 000000003EE0: E0A4C000 00000000
	v_and_b32_e32 v1, 1, v1                                    // 000000003EE8: 26020281
	s_branch 65518                                             // 000000003EEC: BF82FFEE <print+0x1ea8>
	global_load_dwordx2 v[6:7], v[6:7], off                    // 000000003EF0: DC548000 067F0006
	s_and_saveexec_b64 s[14:15], s[0:1]                        // 000000003EF8: BE8E2000
	s_cbranch_execz 65048                                      // 000000003EFC: BF88FE18 <print+0x1760>
	global_load_dwordx2 v[8:9], v33, s[8:9] offset:40          // 000000003F00: DC548028 08080021
	global_load_dwordx2 v[18:19], v33, s[8:9] offset:24 sc0 sc1// 000000003F08: DE558018 12080021
	global_load_dwordx2 v[10:11], v33, s[8:9]                  // 000000003F10: DC548000 0A080021
	s_waitcnt vmcnt(2)                                         // 000000003F18: BF8C0F72
	v_readfirstlane_b32 s16, v8                                // 000000003F1C: 7E200508
	v_readfirstlane_b32 s17, v9                                // 000000003F20: 7E220509
	s_add_u32 s18, s16, 1                                      // 000000003F24: 80128110
	s_addc_u32 s19, s17, 0                                     // 000000003F28: 82138011
	s_add_u32 s0, s18, s12                                     // 000000003F2C: 80000C12
	s_addc_u32 s1, s19, s13                                    // 000000003F30: 82010D13
	s_cmp_eq_u64 s[0:1], 0                                     // 000000003F34: BF128000
	s_cselect_b32 s1, s19, s1                                  // 000000003F38: 85010113
	s_cselect_b32 s0, s18, s0                                  // 000000003F3C: 85000012
	s_and_b64 s[12:13], s[0:1], s[16:17]                       // 000000003F40: 868C1000
	s_mul_i32 s13, s13, 24                                     // 000000003F44: 920D980D
	s_mul_hi_u32 s16, s12, 24                                  // 000000003F48: 9610980C
	s_mul_i32 s12, s12, 24                                     // 000000003F4C: 920C980C
	s_add_i32 s13, s16, s13                                    // 000000003F50: 810D0D10
	s_waitcnt vmcnt(0)                                         // 000000003F54: BF8C0F70
	v_lshl_add_u64 v[14:15], v[10:11], 0, s[12:13]             // 000000003F58: D208000E 0031010A
	v_mov_b32_e32 v16, s0                                      // 000000003F60: 7E200200
	global_store_dwordx2 v[14:15], v[18:19], off               // 000000003F64: DC748000 007F120E
	v_mov_b32_e32 v17, s1                                      // 000000003F6C: 7E220201
	buffer_wbl2 sc0 sc1                                        // 000000003F70: E0A0C000 00000000
	s_waitcnt vmcnt(0)                                         // 000000003F78: BF8C0F70
	global_atomic_cmpswap_x2 v[10:11], v33, v[16:19], s[8:9] offset:24 sc0 sc1// 000000003F7C: DF858018 0A081021
	s_waitcnt vmcnt(0)                                         // 000000003F84: BF8C0F70
	v_cmp_ne_u64_e32 vcc, v[10:11], v[18:19]                   // 000000003F88: 7DDA250A
	s_and_b64 exec, exec, vcc                                  // 000000003F8C: 86FE6A7E
	s_cbranch_execz 65011                                      // 000000003F90: BF88FDF3 <print+0x1760>
	s_mov_b64 s[12:13], 0                                      // 000000003F94: BE8C0180
	s_sleep 1                                                  // 000000003F98: BF8E0001
	global_store_dwordx2 v[14:15], v[10:11], off               // 000000003F9C: DC748000 007F0A0E
	v_mov_b32_e32 v8, s0                                       // 000000003FA4: 7E100200
	v_mov_b32_e32 v9, s1                                       // 000000003FA8: 7E120201
	buffer_wbl2 sc0 sc1                                        // 000000003FAC: E0A0C000 00000000
	s_waitcnt vmcnt(0)                                         // 000000003FB4: BF8C0F70
	global_atomic_cmpswap_x2 v[8:9], v33, v[8:11], s[8:9] offset:24 sc0 sc1// 000000003FB8: DF858018 08080821
	s_waitcnt vmcnt(0)                                         // 000000003FC0: BF8C0F70
	v_cmp_eq_u64_e32 vcc, v[8:9], v[10:11]                     // 000000003FC4: 7DD41508
	s_or_b64 s[12:13], vcc, s[12:13]                           // 000000003FC8: 878C0C6A
	v_mov_b64_e32 v[10:11], v[8:9]                             // 000000003FCC: 7E147108
	s_andn2_b64 exec, exec, s[12:13]                           // 000000003FD0: 89FE0C7E
	s_cbranch_execnz 65520                                     // 000000003FD4: BF89FFF0 <print+0x1f98>
	s_branch 64993                                             // 000000003FD8: BF82FDE1 <print+0x1760>
	s_branch 295                                               // 000000003FDC: BF820127 <print+0x247c>
	s_cbranch_execz 294                                        // 000000003FE0: BF880126 <print+0x247c>
	v_readfirstlane_b32 s0, v36                                // 000000003FE4: 7E000524
	v_mov_b64_e32 v[0:1], 0                                    // 000000003FE8: 7E007080
	s_nop 0                                                    // 000000003FEC: BF800000
	v_cmp_eq_u32_e64 s[0:1], s0, v36                           // 000000003FF0: D0CA0000 00024800
	s_and_saveexec_b64 s[2:3], s[0:1]                          // 000000003FF8: BE822000
	s_cbranch_execz 66                                         // 000000003FFC: BF880042 <print+0x2108>
	s_waitcnt vmcnt(0)                                         // 000000004000: BF8C0F70
	v_mov_b32_e32 v6, 0                                        // 000000004004: 7E0C0280
	global_load_dwordx2 v[10:11], v6, s[8:9] offset:24 sc0 sc1 // 000000004008: DE558018 0A080006
	s_waitcnt vmcnt(0)                                         // 000000004010: BF8C0F70
	buffer_inv sc0 sc1                                         // 000000004014: E0A4C000 00000000
	global_load_dwordx2 v[0:1], v6, s[8:9] offset:40           // 00000000401C: DC548028 00080006
	global_load_dwordx2 v[8:9], v6, s[8:9]                     // 000000004024: DC548000 08080006
	s_waitcnt vmcnt(1)                                         // 00000000402C: BF8C0F71
	v_and_b32_e32 v0, v0, v10                                  // 000000004030: 26001500
	v_and_b32_e32 v1, v1, v11                                  // 000000004034: 26021701
	v_mul_lo_u32 v1, v1, 24                                    // 000000004038: D2850001 00013101
	v_mul_hi_u32 v7, v0, 24                                    // 000000004040: D2860007 00013100
	v_add_u32_e32 v1, v7, v1                                   // 000000004048: 68020307
	v_mul_lo_u32 v0, v0, 24                                    // 00000000404C: D2850000 00013100
	s_waitcnt vmcnt(0)                                         // 000000004054: BF8C0F70
	v_lshl_add_u64 v[0:1], v[8:9], 0, v[0:1]                   // 000000004058: D2080000 04010108
	global_load_dwordx2 v[8:9], v[0:1], off sc0 sc1            // 000000004060: DE558000 087F0000
	s_waitcnt vmcnt(0)                                         // 000000004068: BF8C0F70
	global_atomic_cmpswap_x2 v[0:1], v6, v[8:11], s[8:9] offset:24 sc0 sc1// 00000000406C: DF858018 00080806
	s_waitcnt vmcnt(0)                                         // 000000004074: BF8C0F70
	buffer_inv sc0 sc1                                         // 000000004078: E0A4C000 00000000
	v_cmp_ne_u64_e32 vcc, v[0:1], v[10:11]                     // 000000004080: 7DDA1500
	s_and_saveexec_b64 s[4:5], vcc                             // 000000004084: BE84206A
	s_cbranch_execz 30                                         // 000000004088: BF88001E <print+0x2104>
	s_mov_b64 s[10:11], 0                                      // 00000000408C: BE8A0180
	s_sleep 1                                                  // 000000004090: BF8E0001
	global_load_dwordx2 v[8:9], v6, s[8:9] offset:40           // 000000004094: DC548028 08080006
	global_load_dwordx2 v[12:13], v6, s[8:9]                   // 00000000409C: DC548000 0C080006
	v_mov_b64_e32 v[10:11], v[0:1]                             // 0000000040A4: 7E147100
	s_waitcnt vmcnt(1)                                         // 0000000040A8: BF8C0F71
	v_and_b32_e32 v0, v8, v10                                  // 0000000040AC: 26001508
	s_waitcnt vmcnt(0)                                         // 0000000040B0: BF8C0F70
	v_mad_u64_u32 v[0:1], s[12:13], v0, 24, v[12:13]           // 0000000040B4: D1E80C00 04313100
	v_and_b32_e32 v7, v9, v11                                  // 0000000040BC: 260E1709
	v_mov_b32_e32 v8, v1                                       // 0000000040C0: 7E100301
	v_mad_u64_u32 v[8:9], s[12:13], v7, 24, v[8:9]             // 0000000040C4: D1E80C08 04213107
	v_mov_b32_e32 v1, v8                                       // 0000000040CC: 7E020308
	global_load_dwordx2 v[8:9], v[0:1], off sc0 sc1            // 0000000040D0: DE558000 087F0000
	s_waitcnt vmcnt(0)                                         // 0000000040D8: BF8C0F70
	global_atomic_cmpswap_x2 v[0:1], v6, v[8:11], s[8:9] offset:24 sc0 sc1// 0000000040DC: DF858018 00080806
	s_waitcnt vmcnt(0)                                         // 0000000040E4: BF8C0F70
	buffer_inv sc0 sc1                                         // 0000000040E8: E0A4C000 00000000
	v_cmp_eq_u64_e32 vcc, v[0:1], v[10:11]                     // 0000000040F0: 7DD41500
	s_or_b64 s[10:11], vcc, s[10:11]                           // 0000000040F4: 878A0A6A
	s_andn2_b64 exec, exec, s[10:11]                           // 0000000040F8: 89FE0A7E
	s_cbranch_execnz 65508                                     // 0000000040FC: BF89FFE4 <print+0x2090>
	s_or_b64 exec, exec, s[10:11]                              // 000000004100: 87FE0A7E
	s_or_b64 exec, exec, s[4:5]                                // 000000004104: 87FE047E
	s_or_b64 exec, exec, s[2:3]                                // 000000004108: 87FE027E
	v_mov_b32_e32 v31, 0                                       // 00000000410C: 7E3E0280
	global_load_dwordx2 v[6:7], v31, s[8:9] offset:40          // 000000004110: DC548028 0608001F
	global_load_dwordx4 v[8:11], v31, s[8:9]                   // 000000004118: DC5C8000 0808001F
	v_readfirstlane_b32 s3, v1                                 // 000000004120: 7E060501
	v_readfirstlane_b32 s2, v0                                 // 000000004124: 7E040500
	s_mov_b64 s[4:5], exec                                     // 000000004128: BE84017E
	s_waitcnt vmcnt(1)                                         // 00000000412C: BF8C0F71
	v_readfirstlane_b32 s10, v6                                // 000000004130: 7E140506
	v_readfirstlane_b32 s11, v7                                // 000000004134: 7E160507
	s_and_b64 s[10:11], s[10:11], s[2:3]                       // 000000004138: 868A020A
	s_mul_i32 s12, s11, 24                                     // 00000000413C: 920C980B
	s_mul_hi_u32 s13, s10, 24                                  // 000000004140: 960D980A
	s_add_i32 s13, s13, s12                                    // 000000004144: 810D0C0D
	s_mul_i32 s12, s10, 24                                     // 000000004148: 920C980A
	s_waitcnt vmcnt(0)                                         // 00000000414C: BF8C0F70
	v_lshl_add_u64 v[0:1], v[8:9], 0, s[12:13]                 // 000000004150: D2080000 00310108
	s_and_saveexec_b64 s[12:13], s[0:1]                        // 000000004158: BE8C2000
	s_cbranch_execz 5                                          // 00000000415C: BF880005 <print+0x2174>
	v_mov_b64_e32 v[12:13], s[4:5]                             // 000000004160: 7E187004
	v_mov_b32_e32 v14, 2                                       // 000000004164: 7E1C0282
	v_mov_b32_e32 v15, 1                                       // 000000004168: 7E1E0281
	global_store_dwordx4 v[0:1], v[12:15], off offset:8        // 00000000416C: DC7C8008 007F0C00
	s_or_b64 exec, exec, s[12:13]                              // 000000004174: 87FE0C7E
	s_lshl_b64 s[4:5], s[10:11], 12                            // 000000004178: 8E848C0A
	v_lshl_add_u64 v[10:11], v[10:11], 0, s[4:5]               // 00000000417C: D208000A 0011010A
	s_movk_i32 s4, 0xff1f                                      // 000000004184: B004FF1F
	s_mov_b32 s12, 0                                           // 000000004188: BE8C0080
	v_and_or_b32 v4, v4, s4, 32                                // 00000000418C: D2010004 02800904
	v_mov_b32_e32 v6, v31                                      // 000000004194: 7E0C031F
	v_mov_b32_e32 v7, v31                                      // 000000004198: 7E0E031F
	v_readfirstlane_b32 s4, v10                                // 00000000419C: 7E08050A
	v_readfirstlane_b32 s5, v11                                // 0000000041A0: 7E0A050B
	s_mov_b32 s13, s12                                         // 0000000041A4: BE8D000C
	s_mov_b32 s14, s12                                         // 0000000041A8: BE8E000C
	s_mov_b32 s15, s12                                         // 0000000041AC: BE8F000C
	s_nop 1                                                    // 0000000041B0: BF800001
	global_store_dwordx4 v30, v[4:7], s[4:5]                   // 0000000041B4: DC7C8000 0004041E
	s_nop 1                                                    // 0000000041BC: BF800001
	v_mov_b64_e32 v[4:5], s[12:13]                             // 0000000041C0: 7E08700C
	v_mov_b64_e32 v[6:7], s[14:15]                             // 0000000041C4: 7E0C700E
	global_store_dwordx4 v30, v[4:7], s[4:5] offset:16         // 0000000041C8: DC7C8010 0004041E
	global_store_dwordx4 v30, v[4:7], s[4:5] offset:32         // 0000000041D0: DC7C8020 0004041E
	global_store_dwordx4 v30, v[4:7], s[4:5] offset:48         // 0000000041D8: DC7C8030 0004041E
	s_and_saveexec_b64 s[4:5], s[0:1]                          // 0000000041E0: BE842000
	s_cbranch_execz 83                                         // 0000000041E4: BF880053 <print+0x2334>
	v_mov_b32_e32 v12, 0                                       // 0000000041E8: 7E180280
	global_load_dwordx2 v[16:17], v12, s[8:9] offset:32 sc0 sc1// 0000000041EC: DE558020 1008000C
	global_load_dwordx2 v[4:5], v12, s[8:9] offset:40          // 0000000041F4: DC548028 0408000C
	v_mov_b32_e32 v14, s2                                      // 0000000041FC: 7E1C0202
	v_mov_b32_e32 v15, s3                                      // 000000004200: 7E1E0203
	s_waitcnt vmcnt(0)                                         // 000000004204: BF8C0F70
	v_readfirstlane_b32 s10, v4                                // 000000004208: 7E140504
	v_readfirstlane_b32 s11, v5                                // 00000000420C: 7E160505
	s_and_b64 s[10:11], s[10:11], s[2:3]                       // 000000004210: 868A020A
	s_mul_i32 s11, s11, 24                                     // 000000004214: 920B980B
	s_mul_hi_u32 s12, s10, 24                                  // 000000004218: 960C980A
	s_mul_i32 s10, s10, 24                                     // 00000000421C: 920A980A
	s_add_i32 s11, s12, s11                                    // 000000004220: 810B0B0C
	v_lshl_add_u64 v[8:9], v[8:9], 0, s[10:11]                 // 000000004224: D2080008 00290108
	global_store_dwordx2 v[8:9], v[16:17], off                 // 00000000422C: DC748000 007F1008
	buffer_wbl2 sc0 sc1                                        // 000000004234: E0A0C000 00000000
	s_waitcnt vmcnt(0)                                         // 00000000423C: BF8C0F70
	global_atomic_cmpswap_x2 v[6:7], v12, v[14:17], s[8:9] offset:32 sc0 sc1// 000000004240: DF858020 06080E0C
	s_waitcnt vmcnt(0)                                         // 000000004248: BF8C0F70
	v_cmp_ne_u64_e32 vcc, v[6:7], v[16:17]                     // 00000000424C: 7DDA2106
	s_and_saveexec_b64 s[10:11], vcc                           // 000000004250: BE8A206A
	s_cbranch_execz 17                                         // 000000004254: BF880011 <print+0x229c>
	s_mov_b64 s[12:13], 0                                      // 000000004258: BE8C0180
	s_sleep 1                                                  // 00000000425C: BF8E0001
	global_store_dwordx2 v[8:9], v[6:7], off                   // 000000004260: DC748000 007F0608
	v_mov_b32_e32 v4, s2                                       // 000000004268: 7E080202
	v_mov_b32_e32 v5, s3                                       // 00000000426C: 7E0A0203
	buffer_wbl2 sc0 sc1                                        // 000000004270: E0A0C000 00000000
	s_waitcnt vmcnt(0)                                         // 000000004278: BF8C0F70
	global_atomic_cmpswap_x2 v[4:5], v12, v[4:7], s[8:9] offset:32 sc0 sc1// 00000000427C: DF858020 0408040C
	s_waitcnt vmcnt(0)                                         // 000000004284: BF8C0F70
	v_cmp_eq_u64_e32 vcc, v[4:5], v[6:7]                       // 000000004288: 7DD40D04
	s_or_b64 s[12:13], vcc, s[12:13]                           // 00000000428C: 878C0C6A
	v_mov_b64_e32 v[6:7], v[4:5]                               // 000000004290: 7E0C7104
	s_andn2_b64 exec, exec, s[12:13]                           // 000000004294: 89FE0C7E
	s_cbranch_execnz 65520                                     // 000000004298: BF89FFF0 <print+0x225c>
	s_or_b64 exec, exec, s[10:11]                              // 00000000429C: 87FE0A7E
	v_mov_b32_e32 v7, 0                                        // 0000000042A0: 7E0E0280
	global_load_dwordx2 v[4:5], v7, s[8:9] offset:16           // 0000000042A4: DC548010 04080007
	s_mov_b64 s[10:11], exec                                   // 0000000042AC: BE8A017E
	v_mbcnt_lo_u32_b32 v6, s10, 0                              // 0000000042B0: D28C0006 0001000A
	v_mbcnt_hi_u32_b32 v6, s11, v6                             // 0000000042B8: D28D0006 00020C0B
	v_cmp_eq_u32_e32 vcc, 0, v6                                // 0000000042C0: 7D940C80
	s_and_saveexec_b64 s[12:13], vcc                           // 0000000042C4: BE8C206A
	s_cbranch_execz 7                                          // 0000000042C8: BF880007 <print+0x22e8>
	s_bcnt1_i32_b64 s10, s[10:11]                              // 0000000042CC: BE8A0D0A
	v_mov_b32_e32 v6, s10                                      // 0000000042D0: 7E0C020A
	buffer_wbl2 sc0 sc1                                        // 0000000042D4: E0A0C000 00000000
	s_waitcnt vmcnt(0)                                         // 0000000042DC: BF8C0F70
	global_atomic_add_x2 v[4:5], v[6:7], off offset:8 sc1      // 0000000042E0: DF888008 007F0604
	s_or_b64 exec, exec, s[12:13]                              // 0000000042E8: 87FE0C7E
	s_waitcnt vmcnt(0)                                         // 0000000042EC: BF8C0F70
	global_load_dwordx2 v[6:7], v[4:5], off offset:16          // 0000000042F0: DC548010 067F0004
	s_waitcnt vmcnt(0)                                         // 0000000042F8: BF8C0F70
	v_cmp_eq_u64_e32 vcc, 0, v[6:7]                            // 0000000042FC: 7DD40C80
	s_cbranch_vccnz 12                                         // 000000004300: BF87000C <print+0x2334>
	global_load_dword v4, v[4:5], off offset:24                // 000000004304: DC508018 047F0004
	v_mov_b32_e32 v5, 0                                        // 00000000430C: 7E0A0280
	s_waitcnt vmcnt(0)                                         // 000000004310: BF8C0F70
	v_readfirstlane_b32 s10, v4                                // 000000004314: 7E140504
	s_and_b32 m0, s10, 0xffffff                                // 000000004318: 867CFF0A 00FFFFFF
	buffer_wbl2 sc0 sc1                                        // 000000004320: E0A0C000 00000000
	global_store_dwordx2 v[6:7], v[4:5], off sc0 sc1           // 000000004328: DE758000 007F0406
	s_sendmsg sendmsg(MSG_INTERRUPT)                           // 000000004330: BF900001
	s_or_b64 exec, exec, s[4:5]                                // 000000004334: 87FE047E
	v_lshl_add_u64 v[4:5], v[10:11], 0, v[30:31]               // 000000004338: D2080004 0479010A
	s_branch 8                                                 // 000000004340: BF820008 <print+0x2364>
	s_or_b64 exec, exec, s[4:5]                                // 000000004344: 87FE047E
	v_readfirstlane_b32 s4, v6                                 // 000000004348: 7E080506
	s_cmp_eq_u32 s4, 0                                         // 00000000434C: BF068004
	s_cbranch_scc1 3                                           // 000000004350: BF850003 <print+0x2360>
	s_sleep 1                                                  // 000000004354: BF8E0001
	s_cbranch_execnz 2                                         // 000000004358: BF890002 <print+0x2364>
	s_branch 11                                                // 00000000435C: BF82000B <print+0x238c>
	s_branch 10                                                // 000000004360: BF82000A <print+0x238c>
	v_mov_b32_e32 v6, 1                                        // 000000004364: 7E0C0281
	s_and_saveexec_b64 s[4:5], s[0:1]                          // 000000004368: BE842000
	s_cbranch_execz 65525                                      // 00000000436C: BF88FFF5 <print+0x2344>
	global_load_dword v6, v[0:1], off offset:20 sc0 sc1        // 000000004370: DE518014 067F0000
	s_waitcnt vmcnt(0)                                         // 000000004378: BF8C0F70
	buffer_inv sc0 sc1                                         // 00000000437C: E0A4C000 00000000
	v_and_b32_e32 v6, 1, v6                                    // 000000004384: 260C0C81
	s_branch 65518                                             // 000000004388: BF82FFEE <print+0x2344>
	global_load_dwordx2 v[6:7], v[4:5], off                    // 00000000438C: DC548000 067F0004
	s_and_saveexec_b64 s[4:5], s[0:1]                          // 000000004394: BE842000
	s_cbranch_execz 55                                         // 000000004398: BF880037 <print+0x2478>
	v_mov_b32_e32 v4, 0                                        // 00000000439C: 7E080280
	global_load_dwordx2 v[0:1], v4, s[8:9] offset:40           // 0000000043A0: DC548028 00080004
	global_load_dwordx2 v[12:13], v4, s[8:9] offset:24 sc0 sc1 // 0000000043A8: DE558018 0C080004
	global_load_dwordx2 v[8:9], v4, s[8:9]                     // 0000000043B0: DC548000 08080004
	s_waitcnt vmcnt(2)                                         // 0000000043B8: BF8C0F72
	v_readfirstlane_b32 s10, v0                                // 0000000043BC: 7E140500
	v_readfirstlane_b32 s11, v1                                // 0000000043C0: 7E160501
	s_add_u32 s12, s10, 1                                      // 0000000043C4: 800C810A
	s_addc_u32 s13, s11, 0                                     // 0000000043C8: 820D800B
	s_add_u32 s0, s12, s2                                      // 0000000043CC: 8000020C
	s_addc_u32 s1, s13, s3                                     // 0000000043D0: 8201030D
	s_cmp_eq_u64 s[0:1], 0                                     // 0000000043D4: BF128000
	s_cselect_b32 s1, s13, s1                                  // 0000000043D8: 8501010D
	s_cselect_b32 s0, s12, s0                                  // 0000000043DC: 8500000C
	s_and_b64 s[2:3], s[0:1], s[10:11]                         // 0000000043E0: 86820A00
	s_mul_i32 s3, s3, 24                                       // 0000000043E4: 92039803
	s_mul_hi_u32 s10, s2, 24                                   // 0000000043E8: 960A9802
	s_mul_i32 s2, s2, 24                                       // 0000000043EC: 92029802
	s_add_i32 s3, s10, s3                                      // 0000000043F0: 8103030A
	s_waitcnt vmcnt(0)                                         // 0000000043F4: BF8C0F70
	v_lshl_add_u64 v[0:1], v[8:9], 0, s[2:3]                   // 0000000043F8: D2080000 00090108
	v_mov_b32_e32 v10, s0                                      // 000000004400: 7E140200
	global_store_dwordx2 v[0:1], v[12:13], off                 // 000000004404: DC748000 007F0C00
	v_mov_b32_e32 v11, s1                                      // 00000000440C: 7E160201
	buffer_wbl2 sc0 sc1                                        // 000000004410: E0A0C000 00000000
	s_waitcnt vmcnt(0)                                         // 000000004418: BF8C0F70
	global_atomic_cmpswap_x2 v[10:11], v4, v[10:13], s[8:9] offset:24 sc0 sc1// 00000000441C: DF858018 0A080A04
	s_mov_b64 s[2:3], 0                                        // 000000004424: BE820180
	s_waitcnt vmcnt(0)                                         // 000000004428: BF8C0F70
	v_cmp_ne_u64_e32 vcc, v[10:11], v[12:13]                   // 00000000442C: 7DDA190A
	s_and_b64 exec, exec, vcc                                  // 000000004430: 86FE6A7E
	s_cbranch_execz 16                                         // 000000004434: BF880010 <print+0x2478>
	s_sleep 1                                                  // 000000004438: BF8E0001
	global_store_dwordx2 v[0:1], v[10:11], off                 // 00000000443C: DC748000 007F0A00
	v_mov_b32_e32 v8, s0                                       // 000000004444: 7E100200
	v_mov_b32_e32 v9, s1                                       // 000000004448: 7E120201
	buffer_wbl2 sc0 sc1                                        // 00000000444C: E0A0C000 00000000
	s_waitcnt vmcnt(0)                                         // 000000004454: BF8C0F70
	global_atomic_cmpswap_x2 v[8:9], v4, v[8:11], s[8:9] offset:24 sc0 sc1// 000000004458: DF858018 08080804
	s_waitcnt vmcnt(0)                                         // 000000004460: BF8C0F70
	v_cmp_eq_u64_e32 vcc, v[8:9], v[10:11]                     // 000000004464: 7DD41508
	s_or_b64 s[2:3], vcc, s[2:3]                               // 000000004468: 8782026A
	v_mov_b64_e32 v[10:11], v[8:9]                             // 00000000446C: 7E147108
	s_andn2_b64 exec, exec, s[2:3]                             // 000000004470: 89FE027E
	s_cbranch_execnz 65520                                     // 000000004474: BF89FFF0 <print+0x2438>
	s_or_b64 exec, exec, s[4:5]                                // 000000004478: 87FE047E
	v_readfirstlane_b32 s0, v36                                // 00000000447C: 7E000524
	v_mov_b64_e32 v[0:1], 0                                    // 000000004480: 7E007080
	s_nop 0                                                    // 000000004484: BF800000
	v_cmp_eq_u32_e64 s[0:1], s0, v36                           // 000000004488: D0CA0000 00024800
	s_and_saveexec_b64 s[2:3], s[0:1]                          // 000000004490: BE822000
	s_cbranch_execz 66                                         // 000000004494: BF880042 <print+0x25a0>
	s_waitcnt vmcnt(0)                                         // 000000004498: BF8C0F70
	v_mov_b32_e32 v4, 0                                        // 00000000449C: 7E080280
	global_load_dwordx2 v[10:11], v4, s[8:9] offset:24 sc0 sc1 // 0000000044A0: DE558018 0A080004
	s_waitcnt vmcnt(0)                                         // 0000000044A8: BF8C0F70
	buffer_inv sc0 sc1                                         // 0000000044AC: E0A4C000 00000000
	global_load_dwordx2 v[0:1], v4, s[8:9] offset:40           // 0000000044B4: DC548028 00080004
	global_load_dwordx2 v[8:9], v4, s[8:9]                     // 0000000044BC: DC548000 08080004
	s_waitcnt vmcnt(1)                                         // 0000000044C4: BF8C0F71
	v_and_b32_e32 v0, v0, v10                                  // 0000000044C8: 26001500
	v_and_b32_e32 v1, v1, v11                                  // 0000000044CC: 26021701
	v_mul_lo_u32 v1, v1, 24                                    // 0000000044D0: D2850001 00013101
	v_mul_hi_u32 v5, v0, 24                                    // 0000000044D8: D2860005 00013100
	v_add_u32_e32 v1, v5, v1                                   // 0000000044E0: 68020305
	v_mul_lo_u32 v0, v0, 24                                    // 0000000044E4: D2850000 00013100
	s_waitcnt vmcnt(0)                                         // 0000000044EC: BF8C0F70
	v_lshl_add_u64 v[0:1], v[8:9], 0, v[0:1]                   // 0000000044F0: D2080000 04010108
	global_load_dwordx2 v[8:9], v[0:1], off sc0 sc1            // 0000000044F8: DE558000 087F0000
	s_waitcnt vmcnt(0)                                         // 000000004500: BF8C0F70
	global_atomic_cmpswap_x2 v[0:1], v4, v[8:11], s[8:9] offset:24 sc0 sc1// 000000004504: DF858018 00080804
	s_waitcnt vmcnt(0)                                         // 00000000450C: BF8C0F70
	buffer_inv sc0 sc1                                         // 000000004510: E0A4C000 00000000
	v_cmp_ne_u64_e32 vcc, v[0:1], v[10:11]                     // 000000004518: 7DDA1500
	s_and_saveexec_b64 s[4:5], vcc                             // 00000000451C: BE84206A
	s_cbranch_execz 30                                         // 000000004520: BF88001E <print+0x259c>
	s_mov_b64 s[10:11], 0                                      // 000000004524: BE8A0180
	s_sleep 1                                                  // 000000004528: BF8E0001
	global_load_dwordx2 v[8:9], v4, s[8:9] offset:40           // 00000000452C: DC548028 08080004
	global_load_dwordx2 v[12:13], v4, s[8:9]                   // 000000004534: DC548000 0C080004
	v_mov_b64_e32 v[10:11], v[0:1]                             // 00000000453C: 7E147100
	s_waitcnt vmcnt(1)                                         // 000000004540: BF8C0F71
	v_and_b32_e32 v0, v8, v10                                  // 000000004544: 26001508
	s_waitcnt vmcnt(0)                                         // 000000004548: BF8C0F70
	v_mad_u64_u32 v[0:1], s[12:13], v0, 24, v[12:13]           // 00000000454C: D1E80C00 04313100
	v_and_b32_e32 v5, v9, v11                                  // 000000004554: 260A1709
	v_mov_b32_e32 v8, v1                                       // 000000004558: 7E100301
	v_mad_u64_u32 v[8:9], s[12:13], v5, 24, v[8:9]             // 00000000455C: D1E80C08 04213105
	v_mov_b32_e32 v1, v8                                       // 000000004564: 7E020308
	global_load_dwordx2 v[8:9], v[0:1], off sc0 sc1            // 000000004568: DE558000 087F0000
	s_waitcnt vmcnt(0)                                         // 000000004570: BF8C0F70
	global_atomic_cmpswap_x2 v[0:1], v4, v[8:11], s[8:9] offset:24 sc0 sc1// 000000004574: DF858018 00080804
	s_waitcnt vmcnt(0)                                         // 00000000457C: BF8C0F70
	buffer_inv sc0 sc1                                         // 000000004580: E0A4C000 00000000
	v_cmp_eq_u64_e32 vcc, v[0:1], v[10:11]                     // 000000004588: 7DD41500
	s_or_b64 s[10:11], vcc, s[10:11]                           // 00000000458C: 878A0A6A
	s_andn2_b64 exec, exec, s[10:11]                           // 000000004590: 89FE0A7E
	s_cbranch_execnz 65508                                     // 000000004594: BF89FFE4 <print+0x2528>
	s_or_b64 exec, exec, s[10:11]                              // 000000004598: 87FE0A7E
	s_or_b64 exec, exec, s[4:5]                                // 00000000459C: 87FE047E
	s_or_b64 exec, exec, s[2:3]                                // 0000000045A0: 87FE027E
	v_mov_b32_e32 v31, 0                                       // 0000000045A4: 7E3E0280
	global_load_dwordx2 v[4:5], v31, s[8:9] offset:40          // 0000000045A8: DC548028 0408001F
	global_load_dwordx4 v[10:13], v31, s[8:9]                  // 0000000045B0: DC5C8000 0A08001F
	v_readfirstlane_b32 s3, v1                                 // 0000000045B8: 7E060501
	v_readfirstlane_b32 s2, v0                                 // 0000000045BC: 7E040500
	s_mov_b64 s[4:5], exec                                     // 0000000045C0: BE84017E
	s_waitcnt vmcnt(1)                                         // 0000000045C4: BF8C0F71
	v_readfirstlane_b32 s10, v4                                // 0000000045C8: 7E140504
	v_readfirstlane_b32 s11, v5                                // 0000000045CC: 7E160505
	s_and_b64 s[10:11], s[10:11], s[2:3]                       // 0000000045D0: 868A020A
	s_mul_i32 s12, s11, 24                                     // 0000000045D4: 920C980B
	s_mul_hi_u32 s13, s10, 24                                  // 0000000045D8: 960D980A
	s_add_i32 s13, s13, s12                                    // 0000000045DC: 810D0C0D
	s_mul_i32 s12, s10, 24                                     // 0000000045E0: 920C980A
	s_waitcnt vmcnt(0)                                         // 0000000045E4: BF8C0F70
	v_lshl_add_u64 v[0:1], v[10:11], 0, s[12:13]               // 0000000045E8: D2080000 0031010A
	s_and_saveexec_b64 s[12:13], s[0:1]                        // 0000000045F0: BE8C2000
	s_cbranch_execz 5                                          // 0000000045F4: BF880005 <print+0x260c>
	v_mov_b64_e32 v[14:15], s[4:5]                             // 0000000045F8: 7E1C7004
	v_mov_b32_e32 v16, 2                                       // 0000000045FC: 7E200282
	v_mov_b32_e32 v17, 1                                       // 000000004600: 7E220281
	global_store_dwordx4 v[0:1], v[14:17], off offset:8        // 000000004604: DC7C8008 007F0E00
	s_or_b64 exec, exec, s[12:13]                              // 00000000460C: 87FE0C7E
	s_lshl_b64 s[4:5], s[10:11], 12                            // 000000004610: 8E848C0A
	v_lshl_add_u64 v[12:13], v[12:13], 0, s[4:5]               // 000000004614: D208000C 0011010C
	s_movk_i32 s4, 0xff1f                                      // 00000000461C: B004FF1F
	v_cvt_f64_i32_e32 v[4:5], v2                               // 000000004620: 7E080902
	s_mov_b32 s12, 0                                           // 000000004624: BE8C0080
	v_and_or_b32 v6, v6, s4, 32                                // 000000004628: D2010006 02800906
	v_mul_f64 v[8:9], s[6:7], v[4:5]                           // 000000004630: D2810008 00020806
	v_readfirstlane_b32 s4, v12                                // 000000004638: 7E08050C
	v_readfirstlane_b32 s5, v13                                // 00000000463C: 7E0A050D
	s_mov_b32 s13, s12                                         // 000000004640: BE8D000C
	s_mov_b32 s14, s12                                         // 000000004644: BE8E000C
	s_mov_b32 s15, s12                                         // 000000004648: BE8F000C
	s_nop 1                                                    // 00000000464C: BF800001
	global_store_dwordx4 v30, v[6:9], s[4:5]                   // 000000004650: DC7C8000 0004061E
	v_mov_b64_e32 v[4:5], s[12:13]                             // 000000004658: 7E08700C
	s_nop 0                                                    // 00000000465C: BF800000
	v_mov_b64_e32 v[6:7], s[14:15]                             // 000000004660: 7E0C700E
	global_store_dwordx4 v30, v[4:7], s[4:5] offset:16         // 000000004664: DC7C8010 0004041E
	global_store_dwordx4 v30, v[4:7], s[4:5] offset:32         // 00000000466C: DC7C8020 0004041E
	global_store_dwordx4 v30, v[4:7], s[4:5] offset:48         // 000000004674: DC7C8030 0004041E
	s_and_saveexec_b64 s[4:5], s[0:1]                          // 00000000467C: BE842000
	s_cbranch_execz 83                                         // 000000004680: BF880053 <print+0x27d0>
	v_mov_b32_e32 v14, 0                                       // 000000004684: 7E1C0280
	global_load_dwordx2 v[18:19], v14, s[8:9] offset:32 sc0 sc1// 000000004688: DE558020 1208000E
	global_load_dwordx2 v[4:5], v14, s[8:9] offset:40          // 000000004690: DC548028 0408000E
	v_mov_b32_e32 v16, s2                                      // 000000004698: 7E200202
	v_mov_b32_e32 v17, s3                                      // 00000000469C: 7E220203
	s_waitcnt vmcnt(0)                                         // 0000000046A0: BF8C0F70
	v_readfirstlane_b32 s10, v4                                // 0000000046A4: 7E140504
	v_readfirstlane_b32 s11, v5                                // 0000000046A8: 7E160505
	s_and_b64 s[10:11], s[10:11], s[2:3]                       // 0000000046AC: 868A020A
	s_mul_i32 s11, s11, 24                                     // 0000000046B0: 920B980B
	s_mul_hi_u32 s12, s10, 24                                  // 0000000046B4: 960C980A
	s_mul_i32 s10, s10, 24                                     // 0000000046B8: 920A980A
	s_add_i32 s11, s12, s11                                    // 0000000046BC: 810B0B0C
	v_lshl_add_u64 v[8:9], v[10:11], 0, s[10:11]               // 0000000046C0: D2080008 0029010A
	global_store_dwordx2 v[8:9], v[18:19], off                 // 0000000046C8: DC748000 007F1208
	buffer_wbl2 sc0 sc1                                        // 0000000046D0: E0A0C000 00000000
	s_waitcnt vmcnt(0)                                         // 0000000046D8: BF8C0F70
	global_atomic_cmpswap_x2 v[6:7], v14, v[16:19], s[8:9] offset:32 sc0 sc1// 0000000046DC: DF858020 0608100E
	s_waitcnt vmcnt(0)                                         // 0000000046E4: BF8C0F70
	v_cmp_ne_u64_e32 vcc, v[6:7], v[18:19]                     // 0000000046E8: 7DDA2506
	s_and_saveexec_b64 s[10:11], vcc                           // 0000000046EC: BE8A206A
	s_cbranch_execz 17                                         // 0000000046F0: BF880011 <print+0x2738>
	s_mov_b64 s[12:13], 0                                      // 0000000046F4: BE8C0180
	s_sleep 1                                                  // 0000000046F8: BF8E0001
	global_store_dwordx2 v[8:9], v[6:7], off                   // 0000000046FC: DC748000 007F0608
	v_mov_b32_e32 v4, s2                                       // 000000004704: 7E080202
	v_mov_b32_e32 v5, s3                                       // 000000004708: 7E0A0203
	buffer_wbl2 sc0 sc1                                        // 00000000470C: E0A0C000 00000000
	s_waitcnt vmcnt(0)                                         // 000000004714: BF8C0F70
	global_atomic_cmpswap_x2 v[4:5], v14, v[4:7], s[8:9] offset:32 sc0 sc1// 000000004718: DF858020 0408040E
	s_waitcnt vmcnt(0)                                         // 000000004720: BF8C0F70
	v_cmp_eq_u64_e32 vcc, v[4:5], v[6:7]                       // 000000004724: 7DD40D04
	s_or_b64 s[12:13], vcc, s[12:13]                           // 000000004728: 878C0C6A
	v_mov_b64_e32 v[6:7], v[4:5]                               // 00000000472C: 7E0C7104
	s_andn2_b64 exec, exec, s[12:13]                           // 000000004730: 89FE0C7E
	s_cbranch_execnz 65520                                     // 000000004734: BF89FFF0 <print+0x26f8>
	s_or_b64 exec, exec, s[10:11]                              // 000000004738: 87FE0A7E
	v_mov_b32_e32 v7, 0                                        // 00000000473C: 7E0E0280
	global_load_dwordx2 v[4:5], v7, s[8:9] offset:16           // 000000004740: DC548010 04080007
	s_mov_b64 s[10:11], exec                                   // 000000004748: BE8A017E
	v_mbcnt_lo_u32_b32 v6, s10, 0                              // 00000000474C: D28C0006 0001000A
	v_mbcnt_hi_u32_b32 v6, s11, v6                             // 000000004754: D28D0006 00020C0B
	v_cmp_eq_u32_e32 vcc, 0, v6                                // 00000000475C: 7D940C80
	s_and_saveexec_b64 s[12:13], vcc                           // 000000004760: BE8C206A
	s_cbranch_execz 7                                          // 000000004764: BF880007 <print+0x2784>
	s_bcnt1_i32_b64 s10, s[10:11]                              // 000000004768: BE8A0D0A
	v_mov_b32_e32 v6, s10                                      // 00000000476C: 7E0C020A
	buffer_wbl2 sc0 sc1                                        // 000000004770: E0A0C000 00000000
	s_waitcnt vmcnt(0)                                         // 000000004778: BF8C0F70
	global_atomic_add_x2 v[4:5], v[6:7], off offset:8 sc1      // 00000000477C: DF888008 007F0604
	s_or_b64 exec, exec, s[12:13]                              // 000000004784: 87FE0C7E
	s_waitcnt vmcnt(0)                                         // 000000004788: BF8C0F70
	global_load_dwordx2 v[6:7], v[4:5], off offset:16          // 00000000478C: DC548010 067F0004
	s_waitcnt vmcnt(0)                                         // 000000004794: BF8C0F70
	v_cmp_eq_u64_e32 vcc, 0, v[6:7]                            // 000000004798: 7DD40C80
	s_cbranch_vccnz 12                                         // 00000000479C: BF87000C <print+0x27d0>
	global_load_dword v4, v[4:5], off offset:24                // 0000000047A0: DC508018 047F0004
	v_mov_b32_e32 v5, 0                                        // 0000000047A8: 7E0A0280
	s_waitcnt vmcnt(0)                                         // 0000000047AC: BF8C0F70
	v_readfirstlane_b32 s10, v4                                // 0000000047B0: 7E140504
	s_and_b32 m0, s10, 0xffffff                                // 0000000047B4: 867CFF0A 00FFFFFF
	buffer_wbl2 sc0 sc1                                        // 0000000047BC: E0A0C000 00000000
	global_store_dwordx2 v[6:7], v[4:5], off sc0 sc1           // 0000000047C4: DE758000 007F0406
	s_sendmsg sendmsg(MSG_INTERRUPT)                           // 0000000047CC: BF900001
	s_or_b64 exec, exec, s[4:5]                                // 0000000047D0: 87FE047E
	v_lshl_add_u64 v[4:5], v[12:13], 0, v[30:31]               // 0000000047D4: D2080004 0479010C
	s_branch 8                                                 // 0000000047DC: BF820008 <print+0x2800>
	s_or_b64 exec, exec, s[4:5]                                // 0000000047E0: 87FE047E
	v_readfirstlane_b32 s4, v6                                 // 0000000047E4: 7E080506
	s_cmp_eq_u32 s4, 0                                         // 0000000047E8: BF068004
	s_cbranch_scc1 3                                           // 0000000047EC: BF850003 <print+0x27fc>
	s_sleep 1                                                  // 0000000047F0: BF8E0001
	s_cbranch_execnz 2                                         // 0000000047F4: BF890002 <print+0x2800>
	s_branch 11                                                // 0000000047F8: BF82000B <print+0x2828>
	s_branch 10                                                // 0000000047FC: BF82000A <print+0x2828>
	v_mov_b32_e32 v6, 1                                        // 000000004800: 7E0C0281
	s_and_saveexec_b64 s[4:5], s[0:1]                          // 000000004804: BE842000
	s_cbranch_execz 65525                                      // 000000004808: BF88FFF5 <print+0x27e0>
	global_load_dword v6, v[0:1], off offset:20 sc0 sc1        // 00000000480C: DE518014 067F0000
	s_waitcnt vmcnt(0)                                         // 000000004814: BF8C0F70
	buffer_inv sc0 sc1                                         // 000000004818: E0A4C000 00000000
	v_and_b32_e32 v6, 1, v6                                    // 000000004820: 260C0C81
	s_branch 65518                                             // 000000004824: BF82FFEE <print+0x27e0>
	global_load_dwordx2 v[0:1], v[4:5], off                    // 000000004828: DC548000 007F0004
	s_and_saveexec_b64 s[4:5], s[0:1]                          // 000000004830: BE842000
	s_cbranch_execz 55                                         // 000000004834: BF880037 <print+0x2914>
	v_mov_b32_e32 v10, 0                                       // 000000004838: 7E140280
	global_load_dwordx2 v[4:5], v10, s[8:9] offset:40          // 00000000483C: DC548028 0408000A
	global_load_dwordx2 v[14:15], v10, s[8:9] offset:24 sc0 sc1// 000000004844: DE558018 0E08000A
	global_load_dwordx2 v[6:7], v10, s[8:9]                    // 00000000484C: DC548000 0608000A
	s_waitcnt vmcnt(2)                                         // 000000004854: BF8C0F72
	v_readfirstlane_b32 s10, v4                                // 000000004858: 7E140504
	v_readfirstlane_b32 s11, v5                                // 00000000485C: 7E160505
	s_add_u32 s12, s10, 1                                      // 000000004860: 800C810A
	s_addc_u32 s13, s11, 0                                     // 000000004864: 820D800B
	s_add_u32 s0, s12, s2                                      // 000000004868: 8000020C
	s_addc_u32 s1, s13, s3                                     // 00000000486C: 8201030D
	s_cmp_eq_u64 s[0:1], 0                                     // 000000004870: BF128000
	s_cselect_b32 s1, s13, s1                                  // 000000004874: 8501010D
	s_cselect_b32 s0, s12, s0                                  // 000000004878: 8500000C
	s_and_b64 s[2:3], s[0:1], s[10:11]                         // 00000000487C: 86820A00
	s_mul_i32 s3, s3, 24                                       // 000000004880: 92039803
	s_mul_hi_u32 s10, s2, 24                                   // 000000004884: 960A9802
	s_mul_i32 s2, s2, 24                                       // 000000004888: 92029802
	s_add_i32 s3, s10, s3                                      // 00000000488C: 8103030A
	s_waitcnt vmcnt(0)                                         // 000000004890: BF8C0F70
	v_lshl_add_u64 v[8:9], v[6:7], 0, s[2:3]                   // 000000004894: D2080008 00090106
	v_mov_b32_e32 v12, s0                                      // 00000000489C: 7E180200
	global_store_dwordx2 v[8:9], v[14:15], off                 // 0000000048A0: DC748000 007F0E08
	v_mov_b32_e32 v13, s1                                      // 0000000048A8: 7E1A0201
	buffer_wbl2 sc0 sc1                                        // 0000000048AC: E0A0C000 00000000
	s_waitcnt vmcnt(0)                                         // 0000000048B4: BF8C0F70
	global_atomic_cmpswap_x2 v[6:7], v10, v[12:15], s[8:9] offset:24 sc0 sc1// 0000000048B8: DF858018 06080C0A
	s_mov_b64 s[2:3], 0                                        // 0000000048C0: BE820180
	s_waitcnt vmcnt(0)                                         // 0000000048C4: BF8C0F70
	v_cmp_ne_u64_e32 vcc, v[6:7], v[14:15]                     // 0000000048C8: 7DDA1D06
	s_and_b64 exec, exec, vcc                                  // 0000000048CC: 86FE6A7E
	s_cbranch_execz 16                                         // 0000000048D0: BF880010 <print+0x2914>
	s_sleep 1                                                  // 0000000048D4: BF8E0001
	global_store_dwordx2 v[8:9], v[6:7], off                   // 0000000048D8: DC748000 007F0608
	v_mov_b32_e32 v4, s0                                       // 0000000048E0: 7E080200
	v_mov_b32_e32 v5, s1                                       // 0000000048E4: 7E0A0201
	buffer_wbl2 sc0 sc1                                        // 0000000048E8: E0A0C000 00000000
	s_waitcnt vmcnt(0)                                         // 0000000048F0: BF8C0F70
	global_atomic_cmpswap_x2 v[4:5], v10, v[4:7], s[8:9] offset:24 sc0 sc1// 0000000048F4: DF858018 0408040A
	s_waitcnt vmcnt(0)                                         // 0000000048FC: BF8C0F70
	v_cmp_eq_u64_e32 vcc, v[4:5], v[6:7]                       // 000000004900: 7DD40D04
	s_or_b64 s[2:3], vcc, s[2:3]                               // 000000004904: 8782026A
	v_mov_b64_e32 v[6:7], v[4:5]                               // 000000004908: 7E0C7104
	s_andn2_b64 exec, exec, s[2:3]                             // 00000000490C: 89FE027E
	s_cbranch_execnz 65520                                     // 000000004910: BF89FFF0 <print+0x28d4>
	s_or_b64 exec, exec, s[4:5]                                // 000000004914: 87FE047E
	v_readfirstlane_b32 s0, v36                                // 000000004918: 7E000524
	v_mov_b64_e32 v[8:9], 0                                    // 00000000491C: 7E107080
	s_nop 0                                                    // 000000004920: BF800000
	v_cmp_eq_u32_e64 s[0:1], s0, v36                           // 000000004924: D0CA0000 00024800
	s_and_saveexec_b64 s[2:3], s[0:1]                          // 00000000492C: BE822000
	s_cbranch_execz 65                                         // 000000004930: BF880041 <print+0x2a38>
	v_mov_b32_e32 v4, 0                                        // 000000004934: 7E080280
	global_load_dwordx2 v[10:11], v4, s[8:9] offset:24 sc0 sc1 // 000000004938: DE558018 0A080004
	s_waitcnt vmcnt(0)                                         // 000000004940: BF8C0F70
	buffer_inv sc0 sc1                                         // 000000004944: E0A4C000 00000000
	global_load_dwordx2 v[6:7], v4, s[8:9] offset:40           // 00000000494C: DC548028 06080004
	global_load_dwordx2 v[8:9], v4, s[8:9]                     // 000000004954: DC548000 08080004
	s_waitcnt vmcnt(1)                                         // 00000000495C: BF8C0F71
	v_and_b32_e32 v5, v6, v10                                  // 000000004960: 260A1506
	v_and_b32_e32 v6, v7, v11                                  // 000000004964: 260C1707
	v_mul_lo_u32 v6, v6, 24                                    // 000000004968: D2850006 00013106
	v_mul_hi_u32 v7, v5, 24                                    // 000000004970: D2860007 00013105
	v_add_u32_e32 v7, v7, v6                                   // 000000004978: 680E0D07
	v_mul_lo_u32 v6, v5, 24                                    // 00000000497C: D2850006 00013105
	s_waitcnt vmcnt(0)                                         // 000000004984: BF8C0F70
	v_lshl_add_u64 v[6:7], v[8:9], 0, v[6:7]                   // 000000004988: D2080006 04190108
	global_load_dwordx2 v[8:9], v[6:7], off sc0 sc1            // 000000004990: DE558000 087F0006
	s_waitcnt vmcnt(0)                                         // 000000004998: BF8C0F70
	global_atomic_cmpswap_x2 v[8:9], v4, v[8:11], s[8:9] offset:24 sc0 sc1// 00000000499C: DF858018 08080804
	s_waitcnt vmcnt(0)                                         // 0000000049A4: BF8C0F70
	buffer_inv sc0 sc1                                         // 0000000049A8: E0A4C000 00000000
	v_cmp_ne_u64_e32 vcc, v[8:9], v[10:11]                     // 0000000049B0: 7DDA1508
	s_and_saveexec_b64 s[4:5], vcc                             // 0000000049B4: BE84206A
	s_cbranch_execz 30                                         // 0000000049B8: BF88001E <print+0x2a34>
	s_mov_b64 s[10:11], 0                                      // 0000000049BC: BE8A0180
	s_sleep 1                                                  // 0000000049C0: BF8E0001
	global_load_dwordx2 v[6:7], v4, s[8:9] offset:40           // 0000000049C4: DC548028 06080004
	global_load_dwordx2 v[12:13], v4, s[8:9]                   // 0000000049CC: DC548000 0C080004
	v_mov_b64_e32 v[10:11], v[8:9]                             // 0000000049D4: 7E147108
	s_waitcnt vmcnt(1)                                         // 0000000049D8: BF8C0F71
	v_and_b32_e32 v6, v6, v10                                  // 0000000049DC: 260C1506
	v_and_b32_e32 v5, v7, v11                                  // 0000000049E0: 260A1707
	s_waitcnt vmcnt(0)                                         // 0000000049E4: BF8C0F70
	v_mad_u64_u32 v[6:7], s[12:13], v6, 24, v[12:13]           // 0000000049E8: D1E80C06 04313106
	v_mov_b32_e32 v8, v7                                       // 0000000049F0: 7E100307
	v_mad_u64_u32 v[8:9], s[12:13], v5, 24, v[8:9]             // 0000000049F4: D1E80C08 04213105
	v_mov_b32_e32 v7, v8                                       // 0000000049FC: 7E0E0308
	global_load_dwordx2 v[8:9], v[6:7], off sc0 sc1            // 000000004A00: DE558000 087F0006
	s_waitcnt vmcnt(0)                                         // 000000004A08: BF8C0F70
	global_atomic_cmpswap_x2 v[8:9], v4, v[8:11], s[8:9] offset:24 sc0 sc1// 000000004A0C: DF858018 08080804
	s_waitcnt vmcnt(0)                                         // 000000004A14: BF8C0F70
	buffer_inv sc0 sc1                                         // 000000004A18: E0A4C000 00000000
	v_cmp_eq_u64_e32 vcc, v[8:9], v[10:11]                     // 000000004A20: 7DD41508
	s_or_b64 s[10:11], vcc, s[10:11]                           // 000000004A24: 878A0A6A
	s_andn2_b64 exec, exec, s[10:11]                           // 000000004A28: 89FE0A7E
	s_cbranch_execnz 65508                                     // 000000004A2C: BF89FFE4 <print+0x29c0>
	s_or_b64 exec, exec, s[10:11]                              // 000000004A30: 87FE0A7E
	s_or_b64 exec, exec, s[4:5]                                // 000000004A34: 87FE047E
	s_or_b64 exec, exec, s[2:3]                                // 000000004A38: 87FE027E
	v_mov_b32_e32 v31, 0                                       // 000000004A3C: 7E3E0280
	global_load_dwordx2 v[10:11], v31, s[8:9] offset:40        // 000000004A40: DC548028 0A08001F
	global_load_dwordx4 v[4:7], v31, s[8:9]                    // 000000004A48: DC5C8000 0408001F
	v_readfirstlane_b32 s3, v9                                 // 000000004A50: 7E060509
	v_readfirstlane_b32 s2, v8                                 // 000000004A54: 7E040508
	s_mov_b64 s[4:5], exec                                     // 000000004A58: BE84017E
	s_waitcnt vmcnt(1)                                         // 000000004A5C: BF8C0F71
	v_readfirstlane_b32 s10, v10                               // 000000004A60: 7E14050A
	v_readfirstlane_b32 s11, v11                               // 000000004A64: 7E16050B
	s_and_b64 s[10:11], s[10:11], s[2:3]                       // 000000004A68: 868A020A
	s_mul_i32 s12, s11, 24                                     // 000000004A6C: 920C980B
	s_mul_hi_u32 s13, s10, 24                                  // 000000004A70: 960D980A
	s_add_i32 s13, s13, s12                                    // 000000004A74: 810D0C0D
	s_mul_i32 s12, s10, 24                                     // 000000004A78: 920C980A
	s_waitcnt vmcnt(0)                                         // 000000004A7C: BF8C0F70
	v_lshl_add_u64 v[8:9], v[4:5], 0, s[12:13]                 // 000000004A80: D2080008 00310104
	s_and_saveexec_b64 s[12:13], s[0:1]                        // 000000004A88: BE8C2000
	s_cbranch_execz 5                                          // 000000004A8C: BF880005 <print+0x2aa4>
	v_mov_b64_e32 v[10:11], s[4:5]                             // 000000004A90: 7E147004
	v_mov_b32_e32 v12, 2                                       // 000000004A94: 7E180282
	v_mov_b32_e32 v13, 1                                       // 000000004A98: 7E1A0281
	global_store_dwordx4 v[8:9], v[10:13], off offset:8        // 000000004A9C: DC7C8008 007F0A08
	s_or_b64 exec, exec, s[12:13]                              // 000000004AA4: 87FE0C7E
	s_mov_b32 s12, 0                                           // 000000004AA8: BE8C0080
	s_lshl_b64 s[4:5], s[10:11], 12                            // 000000004AAC: 8E848C0A
	s_mov_b32 s13, s12                                         // 000000004AB0: BE8D000C
	v_lshl_add_u64 v[10:11], v[6:7], 0, s[4:5]                 // 000000004AB4: D208000A 00110106
	s_movk_i32 s4, 0xff1f                                      // 000000004ABC: B004FF1F
	s_mov_b32 s14, s12                                         // 000000004AC0: BE8E000C
	s_mov_b32 s15, s12                                         // 000000004AC4: BE8F000C
	v_mov_b64_e32 v[12:13], s[12:13]                           // 000000004AC8: 7E18700C
	v_and_or_b32 v0, v0, s4, 32                                // 000000004ACC: D2010000 02800900
	v_readfirstlane_b32 s4, v10                                // 000000004AD4: 7E08050A
	v_readfirstlane_b32 s5, v11                                // 000000004AD8: 7E0A050B
	v_mov_b64_e32 v[14:15], s[14:15]                           // 000000004ADC: 7E1C700E
	s_nop 3                                                    // 000000004AE0: BF800003
	global_store_dwordx4 v30, v[0:3], s[4:5]                   // 000000004AE4: DC7C8000 0004001E
	global_store_dwordx4 v30, v[12:15], s[4:5] offset:16       // 000000004AEC: DC7C8010 00040C1E
	global_store_dwordx4 v30, v[12:15], s[4:5] offset:32       // 000000004AF4: DC7C8020 00040C1E
	global_store_dwordx4 v30, v[12:15], s[4:5] offset:48       // 000000004AFC: DC7C8030 00040C1E
	s_and_saveexec_b64 s[4:5], s[0:1]                          // 000000004B04: BE842000
	s_cbranch_execz 83                                         // 000000004B08: BF880053 <print+0x2c58>
	v_mov_b32_e32 v12, 0                                       // 000000004B0C: 7E180280
	global_load_dwordx2 v[16:17], v12, s[8:9] offset:32 sc0 sc1// 000000004B10: DE558020 1008000C
	global_load_dwordx2 v[0:1], v12, s[8:9] offset:40          // 000000004B18: DC548028 0008000C
	v_mov_b32_e32 v14, s2                                      // 000000004B20: 7E1C0202
	v_mov_b32_e32 v15, s3                                      // 000000004B24: 7E1E0203
	s_waitcnt vmcnt(0)                                         // 000000004B28: BF8C0F70
	v_readfirstlane_b32 s10, v0                                // 000000004B2C: 7E140500
	v_readfirstlane_b32 s11, v1                                // 000000004B30: 7E160501
	s_and_b64 s[10:11], s[10:11], s[2:3]                       // 000000004B34: 868A020A
	s_mul_i32 s11, s11, 24                                     // 000000004B38: 920B980B
	s_mul_hi_u32 s12, s10, 24                                  // 000000004B3C: 960C980A
	s_mul_i32 s10, s10, 24                                     // 000000004B40: 920A980A
	s_add_i32 s11, s12, s11                                    // 000000004B44: 810B0B0C
	v_lshl_add_u64 v[0:1], v[4:5], 0, s[10:11]                 // 000000004B48: D2080000 00290104
	global_store_dwordx2 v[0:1], v[16:17], off                 // 000000004B50: DC748000 007F1000
	buffer_wbl2 sc0 sc1                                        // 000000004B58: E0A0C000 00000000
	s_waitcnt vmcnt(0)                                         // 000000004B60: BF8C0F70
	global_atomic_cmpswap_x2 v[6:7], v12, v[14:17], s[8:9] offset:32 sc0 sc1// 000000004B64: DF858020 06080E0C
	s_waitcnt vmcnt(0)                                         // 000000004B6C: BF8C0F70
	v_cmp_ne_u64_e32 vcc, v[6:7], v[16:17]                     // 000000004B70: 7DDA2106
	s_and_saveexec_b64 s[10:11], vcc                           // 000000004B74: BE8A206A
	s_cbranch_execz 17                                         // 000000004B78: BF880011 <print+0x2bc0>
	s_mov_b64 s[12:13], 0                                      // 000000004B7C: BE8C0180
	s_sleep 1                                                  // 000000004B80: BF8E0001
	global_store_dwordx2 v[0:1], v[6:7], off                   // 000000004B84: DC748000 007F0600
	v_mov_b32_e32 v4, s2                                       // 000000004B8C: 7E080202
	v_mov_b32_e32 v5, s3                                       // 000000004B90: 7E0A0203
	buffer_wbl2 sc0 sc1                                        // 000000004B94: E0A0C000 00000000
	s_waitcnt vmcnt(0)                                         // 000000004B9C: BF8C0F70
	global_atomic_cmpswap_x2 v[4:5], v12, v[4:7], s[8:9] offset:32 sc0 sc1// 000000004BA0: DF858020 0408040C
	s_waitcnt vmcnt(0)                                         // 000000004BA8: BF8C0F70
	v_cmp_eq_u64_e32 vcc, v[4:5], v[6:7]                       // 000000004BAC: 7DD40D04
	s_or_b64 s[12:13], vcc, s[12:13]                           // 000000004BB0: 878C0C6A
	v_mov_b64_e32 v[6:7], v[4:5]                               // 000000004BB4: 7E0C7104
	s_andn2_b64 exec, exec, s[12:13]                           // 000000004BB8: 89FE0C7E
	s_cbranch_execnz 65520                                     // 000000004BBC: BF89FFF0 <print+0x2b80>
	s_or_b64 exec, exec, s[10:11]                              // 000000004BC0: 87FE0A7E
	v_mov_b32_e32 v5, 0                                        // 000000004BC4: 7E0A0280
	global_load_dwordx2 v[0:1], v5, s[8:9] offset:16           // 000000004BC8: DC548010 00080005
	s_mov_b64 s[10:11], exec                                   // 000000004BD0: BE8A017E
	v_mbcnt_lo_u32_b32 v4, s10, 0                              // 000000004BD4: D28C0004 0001000A
	v_mbcnt_hi_u32_b32 v4, s11, v4                             // 000000004BDC: D28D0004 0002080B
	v_cmp_eq_u32_e32 vcc, 0, v4                                // 000000004BE4: 7D940880
	s_and_saveexec_b64 s[12:13], vcc                           // 000000004BE8: BE8C206A
	s_cbranch_execz 7                                          // 000000004BEC: BF880007 <print+0x2c0c>
	s_bcnt1_i32_b64 s10, s[10:11]                              // 000000004BF0: BE8A0D0A
	v_mov_b32_e32 v4, s10                                      // 000000004BF4: 7E08020A
	buffer_wbl2 sc0 sc1                                        // 000000004BF8: E0A0C000 00000000
	s_waitcnt vmcnt(0)                                         // 000000004C00: BF8C0F70
	global_atomic_add_x2 v[0:1], v[4:5], off offset:8 sc1      // 000000004C04: DF888008 007F0400
	s_or_b64 exec, exec, s[12:13]                              // 000000004C0C: 87FE0C7E
	s_waitcnt vmcnt(0)                                         // 000000004C10: BF8C0F70
	global_load_dwordx2 v[4:5], v[0:1], off offset:16          // 000000004C14: DC548010 047F0000
	s_waitcnt vmcnt(0)                                         // 000000004C1C: BF8C0F70
	v_cmp_eq_u64_e32 vcc, 0, v[4:5]                            // 000000004C20: 7DD40880
	s_cbranch_vccnz 12                                         // 000000004C24: BF87000C <print+0x2c58>
	global_load_dword v0, v[0:1], off offset:24                // 000000004C28: DC508018 007F0000
	v_mov_b32_e32 v1, 0                                        // 000000004C30: 7E020280
	s_waitcnt vmcnt(0)                                         // 000000004C34: BF8C0F70
	v_readfirstlane_b32 s10, v0                                // 000000004C38: 7E140500
	s_and_b32 m0, s10, 0xffffff                                // 000000004C3C: 867CFF0A 00FFFFFF
	buffer_wbl2 sc0 sc1                                        // 000000004C44: E0A0C000 00000000
	global_store_dwordx2 v[4:5], v[0:1], off sc0 sc1           // 000000004C4C: DE758000 007F0004
	s_sendmsg sendmsg(MSG_INTERRUPT)                           // 000000004C54: BF900001
	s_or_b64 exec, exec, s[4:5]                                // 000000004C58: 87FE047E
	v_lshl_add_u64 v[0:1], v[10:11], 0, v[30:31]               // 000000004C5C: D2080000 0479010A
	s_branch 8                                                 // 000000004C64: BF820008 <print+0x2c88>
	s_or_b64 exec, exec, s[4:5]                                // 000000004C68: 87FE047E
	v_readfirstlane_b32 s4, v4                                 // 000000004C6C: 7E080504
	s_cmp_eq_u32 s4, 0                                         // 000000004C70: BF068004
	s_cbranch_scc1 3                                           // 000000004C74: BF850003 <print+0x2c84>
	s_sleep 1                                                  // 000000004C78: BF8E0001
	s_cbranch_execnz 2                                         // 000000004C7C: BF890002 <print+0x2c88>
	s_branch 11                                                // 000000004C80: BF82000B <print+0x2cb0>
	s_branch 10                                                // 000000004C84: BF82000A <print+0x2cb0>
	v_mov_b32_e32 v4, 1                                        // 000000004C88: 7E080281
	s_and_saveexec_b64 s[4:5], s[0:1]                          // 000000004C8C: BE842000
	s_cbranch_execz 65525                                      // 000000004C90: BF88FFF5 <print+0x2c68>
	global_load_dword v4, v[8:9], off offset:20 sc0 sc1        // 000000004C94: DE518014 047F0008
	s_waitcnt vmcnt(0)                                         // 000000004C9C: BF8C0F70
	buffer_inv sc0 sc1                                         // 000000004CA0: E0A4C000 00000000
	v_and_b32_e32 v4, 1, v4                                    // 000000004CA8: 26080881
	s_branch 65518                                             // 000000004CAC: BF82FFEE <print+0x2c68>
	global_load_dwordx2 v[4:5], v[0:1], off                    // 000000004CB0: DC548000 047F0000
	s_and_saveexec_b64 s[4:5], s[0:1]                          // 000000004CB8: BE842000
	s_cbranch_execz 55                                         // 000000004CBC: BF880037 <print+0x2d9c>
	v_mov_b32_e32 v10, 0                                       // 000000004CC0: 7E140280
	global_load_dwordx2 v[0:1], v10, s[8:9] offset:40          // 000000004CC4: DC548028 0008000A
	global_load_dwordx2 v[14:15], v10, s[8:9] offset:24 sc0 sc1// 000000004CCC: DE558018 0E08000A
	global_load_dwordx2 v[6:7], v10, s[8:9]                    // 000000004CD4: DC548000 0608000A
	s_waitcnt vmcnt(2)                                         // 000000004CDC: BF8C0F72
	v_readfirstlane_b32 s10, v0                                // 000000004CE0: 7E140500
	v_readfirstlane_b32 s11, v1                                // 000000004CE4: 7E160501
	s_add_u32 s12, s10, 1                                      // 000000004CE8: 800C810A
	s_addc_u32 s13, s11, 0                                     // 000000004CEC: 820D800B
	s_add_u32 s0, s12, s2                                      // 000000004CF0: 8000020C
	s_addc_u32 s1, s13, s3                                     // 000000004CF4: 8201030D
	s_cmp_eq_u64 s[0:1], 0                                     // 000000004CF8: BF128000
	s_cselect_b32 s1, s13, s1                                  // 000000004CFC: 8501010D
	s_cselect_b32 s0, s12, s0                                  // 000000004D00: 8500000C
	s_and_b64 s[2:3], s[0:1], s[10:11]                         // 000000004D04: 86820A00
	s_mul_i32 s3, s3, 24                                       // 000000004D08: 92039803
	s_mul_hi_u32 s10, s2, 24                                   // 000000004D0C: 960A9802
	s_mul_i32 s2, s2, 24                                       // 000000004D10: 92029802
	s_add_i32 s3, s10, s3                                      // 000000004D14: 8103030A
	s_waitcnt vmcnt(0)                                         // 000000004D18: BF8C0F70
	v_lshl_add_u64 v[0:1], v[6:7], 0, s[2:3]                   // 000000004D1C: D2080000 00090106
	v_mov_b32_e32 v12, s0                                      // 000000004D24: 7E180200
	global_store_dwordx2 v[0:1], v[14:15], off                 // 000000004D28: DC748000 007F0E00
	v_mov_b32_e32 v13, s1                                      // 000000004D30: 7E1A0201
	buffer_wbl2 sc0 sc1                                        // 000000004D34: E0A0C000 00000000
	s_waitcnt vmcnt(0)                                         // 000000004D3C: BF8C0F70
	global_atomic_cmpswap_x2 v[8:9], v10, v[12:15], s[8:9] offset:24 sc0 sc1// 000000004D40: DF858018 08080C0A
	s_mov_b64 s[2:3], 0                                        // 000000004D48: BE820180
	s_waitcnt vmcnt(0)                                         // 000000004D4C: BF8C0F70
	v_cmp_ne_u64_e32 vcc, v[8:9], v[14:15]                     // 000000004D50: 7DDA1D08
	s_and_b64 exec, exec, vcc                                  // 000000004D54: 86FE6A7E
	s_cbranch_execz 16                                         // 000000004D58: BF880010 <print+0x2d9c>
	s_sleep 1                                                  // 000000004D5C: BF8E0001
	global_store_dwordx2 v[0:1], v[8:9], off                   // 000000004D60: DC748000 007F0800
	v_mov_b32_e32 v6, s0                                       // 000000004D68: 7E0C0200
	v_mov_b32_e32 v7, s1                                       // 000000004D6C: 7E0E0201
	buffer_wbl2 sc0 sc1                                        // 000000004D70: E0A0C000 00000000
	s_waitcnt vmcnt(0)                                         // 000000004D78: BF8C0F70
	global_atomic_cmpswap_x2 v[6:7], v10, v[6:9], s[8:9] offset:24 sc0 sc1// 000000004D7C: DF858018 0608060A
	s_waitcnt vmcnt(0)                                         // 000000004D84: BF8C0F70
	v_cmp_eq_u64_e32 vcc, v[6:7], v[8:9]                       // 000000004D88: 7DD41106
	s_or_b64 s[2:3], vcc, s[2:3]                               // 000000004D8C: 8782026A
	v_mov_b64_e32 v[8:9], v[6:7]                               // 000000004D90: 7E107106
	s_andn2_b64 exec, exec, s[2:3]                             // 000000004D94: 89FE027E
	s_cbranch_execnz 65520                                     // 000000004D98: BF89FFF0 <print+0x2d5c>
	s_or_b64 exec, exec, s[4:5]                                // 000000004D9C: 87FE047E
	v_readfirstlane_b32 s0, v36                                // 000000004DA0: 7E000524
	v_mov_b64_e32 v[0:1], 0                                    // 000000004DA4: 7E007080
	s_nop 0                                                    // 000000004DA8: BF800000
	v_cmp_eq_u32_e64 s[0:1], s0, v36                           // 000000004DAC: D0CA0000 00024800
	s_and_saveexec_b64 s[2:3], s[0:1]                          // 000000004DB4: BE822000
	s_cbranch_execz 65                                         // 000000004DB8: BF880041 <print+0x2ec0>
	v_mov_b32_e32 v6, 0                                        // 000000004DBC: 7E0C0280
	global_load_dwordx2 v[10:11], v6, s[8:9] offset:24 sc0 sc1 // 000000004DC0: DE558018 0A080006
	s_waitcnt vmcnt(0)                                         // 000000004DC8: BF8C0F70
	buffer_inv sc0 sc1                                         // 000000004DCC: E0A4C000 00000000
	global_load_dwordx2 v[0:1], v6, s[8:9] offset:40           // 000000004DD4: DC548028 00080006
	global_load_dwordx2 v[8:9], v6, s[8:9]                     // 000000004DDC: DC548000 08080006
	s_waitcnt vmcnt(1)                                         // 000000004DE4: BF8C0F71
	v_and_b32_e32 v0, v0, v10                                  // 000000004DE8: 26001500
	v_and_b32_e32 v1, v1, v11                                  // 000000004DEC: 26021701
	v_mul_lo_u32 v1, v1, 24                                    // 000000004DF0: D2850001 00013101
	v_mul_hi_u32 v7, v0, 24                                    // 000000004DF8: D2860007 00013100
	v_add_u32_e32 v1, v7, v1                                   // 000000004E00: 68020307
	v_mul_lo_u32 v0, v0, 24                                    // 000000004E04: D2850000 00013100
	s_waitcnt vmcnt(0)                                         // 000000004E0C: BF8C0F70
	v_lshl_add_u64 v[0:1], v[8:9], 0, v[0:1]                   // 000000004E10: D2080000 04010108
	global_load_dwordx2 v[8:9], v[0:1], off sc0 sc1            // 000000004E18: DE558000 087F0000
	s_waitcnt vmcnt(0)                                         // 000000004E20: BF8C0F70
	global_atomic_cmpswap_x2 v[0:1], v6, v[8:11], s[8:9] offset:24 sc0 sc1// 000000004E24: DF858018 00080806
	s_waitcnt vmcnt(0)                                         // 000000004E2C: BF8C0F70
	buffer_inv sc0 sc1                                         // 000000004E30: E0A4C000 00000000
	v_cmp_ne_u64_e32 vcc, v[0:1], v[10:11]                     // 000000004E38: 7DDA1500
	s_and_saveexec_b64 s[4:5], vcc                             // 000000004E3C: BE84206A
	s_cbranch_execz 30                                         // 000000004E40: BF88001E <print+0x2ebc>
	s_mov_b64 s[10:11], 0                                      // 000000004E44: BE8A0180
	s_sleep 1                                                  // 000000004E48: BF8E0001
	global_load_dwordx2 v[8:9], v6, s[8:9] offset:40           // 000000004E4C: DC548028 08080006
	global_load_dwordx2 v[12:13], v6, s[8:9]                   // 000000004E54: DC548000 0C080006
	v_mov_b64_e32 v[10:11], v[0:1]                             // 000000004E5C: 7E147100
	s_waitcnt vmcnt(1)                                         // 000000004E60: BF8C0F71
	v_and_b32_e32 v0, v8, v10                                  // 000000004E64: 26001508
	s_waitcnt vmcnt(0)                                         // 000000004E68: BF8C0F70
	v_mad_u64_u32 v[0:1], s[12:13], v0, 24, v[12:13]           // 000000004E6C: D1E80C00 04313100
	v_and_b32_e32 v7, v9, v11                                  // 000000004E74: 260E1709
	v_mov_b32_e32 v8, v1                                       // 000000004E78: 7E100301
	v_mad_u64_u32 v[8:9], s[12:13], v7, 24, v[8:9]             // 000000004E7C: D1E80C08 04213107
	v_mov_b32_e32 v1, v8                                       // 000000004E84: 7E020308
	global_load_dwordx2 v[8:9], v[0:1], off sc0 sc1            // 000000004E88: DE558000 087F0000
	s_waitcnt vmcnt(0)                                         // 000000004E90: BF8C0F70
	global_atomic_cmpswap_x2 v[0:1], v6, v[8:11], s[8:9] offset:24 sc0 sc1// 000000004E94: DF858018 00080806
	s_waitcnt vmcnt(0)                                         // 000000004E9C: BF8C0F70
	buffer_inv sc0 sc1                                         // 000000004EA0: E0A4C000 00000000
	v_cmp_eq_u64_e32 vcc, v[0:1], v[10:11]                     // 000000004EA8: 7DD41500
	s_or_b64 s[10:11], vcc, s[10:11]                           // 000000004EAC: 878A0A6A
	s_andn2_b64 exec, exec, s[10:11]                           // 000000004EB0: 89FE0A7E
	s_cbranch_execnz 65508                                     // 000000004EB4: BF89FFE4 <print+0x2e48>
	s_or_b64 exec, exec, s[10:11]                              // 000000004EB8: 87FE0A7E
	s_or_b64 exec, exec, s[4:5]                                // 000000004EBC: 87FE047E
	s_or_b64 exec, exec, s[2:3]                                // 000000004EC0: 87FE027E
	v_mov_b32_e32 v31, 0                                       // 000000004EC4: 7E3E0280
	global_load_dwordx2 v[6:7], v31, s[8:9] offset:40          // 000000004EC8: DC548028 0608001F
	global_load_dwordx4 v[8:11], v31, s[8:9]                   // 000000004ED0: DC5C8000 0808001F
	v_readfirstlane_b32 s3, v1                                 // 000000004ED8: 7E060501
	v_readfirstlane_b32 s2, v0                                 // 000000004EDC: 7E040500
	s_mov_b64 s[4:5], exec                                     // 000000004EE0: BE84017E
	s_waitcnt vmcnt(1)                                         // 000000004EE4: BF8C0F71
	v_readfirstlane_b32 s10, v6                                // 000000004EE8: 7E140506
	v_readfirstlane_b32 s11, v7                                // 000000004EEC: 7E160507
	s_and_b64 s[10:11], s[10:11], s[2:3]                       // 000000004EF0: 868A020A
	s_mul_i32 s12, s11, 24                                     // 000000004EF4: 920C980B
	s_mul_hi_u32 s13, s10, 24                                  // 000000004EF8: 960D980A
	s_add_i32 s13, s13, s12                                    // 000000004EFC: 810D0C0D
	s_mul_i32 s12, s10, 24                                     // 000000004F00: 920C980A
	s_waitcnt vmcnt(0)                                         // 000000004F04: BF8C0F70
	v_lshl_add_u64 v[0:1], v[8:9], 0, s[12:13]                 // 000000004F08: D2080000 00310108
	s_and_saveexec_b64 s[12:13], s[0:1]                        // 000000004F10: BE8C2000
	s_cbranch_execz 5                                          // 000000004F14: BF880005 <print+0x2f2c>
	v_mov_b64_e32 v[12:13], s[4:5]                             // 000000004F18: 7E187004
	v_mov_b32_e32 v14, 2                                       // 000000004F1C: 7E1C0282
	v_mov_b32_e32 v15, 1                                       // 000000004F20: 7E1E0281
	global_store_dwordx4 v[0:1], v[12:15], off offset:8        // 000000004F24: DC7C8008 007F0C00
	s_or_b64 exec, exec, s[12:13]                              // 000000004F2C: 87FE0C7E
	s_lshl_b64 s[4:5], s[10:11], 12                            // 000000004F30: 8E848C0A
	v_lshl_add_u64 v[10:11], v[10:11], 0, s[4:5]               // 000000004F34: D208000A 0011010A
	s_movk_i32 s4, 0xff1f                                      // 000000004F3C: B004FF1F
	s_mov_b32 s12, 0                                           // 000000004F40: BE8C0080
	v_add_u32_e32 v6, 0x61, v2                                 // 000000004F44: 680C04FF 00000061
	v_and_or_b32 v4, v4, s4, 32                                // 000000004F4C: D2010004 02800904
	v_mov_b32_e32 v7, v31                                      // 000000004F54: 7E0E031F
	v_readfirstlane_b32 s4, v10                                // 000000004F58: 7E08050A
	v_readfirstlane_b32 s5, v11                                // 000000004F5C: 7E0A050B
	s_mov_b32 s13, s12                                         // 000000004F60: BE8D000C
	s_mov_b32 s14, s12                                         // 000000004F64: BE8E000C
	s_mov_b32 s15, s12                                         // 000000004F68: BE8F000C
	s_nop 1                                                    // 000000004F6C: BF800001
	global_store_dwordx4 v30, v[4:7], s[4:5]                   // 000000004F70: DC7C8000 0004041E
	s_nop 1                                                    // 000000004F78: BF800001
	v_mov_b64_e32 v[4:5], s[12:13]                             // 000000004F7C: 7E08700C
	v_mov_b64_e32 v[6:7], s[14:15]                             // 000000004F80: 7E0C700E
	global_store_dwordx4 v30, v[4:7], s[4:5] offset:16         // 000000004F84: DC7C8010 0004041E
	global_store_dwordx4 v30, v[4:7], s[4:5] offset:32         // 000000004F8C: DC7C8020 0004041E
	global_store_dwordx4 v30, v[4:7], s[4:5] offset:48         // 000000004F94: DC7C8030 0004041E
	s_and_saveexec_b64 s[4:5], s[0:1]                          // 000000004F9C: BE842000
	s_cbranch_execz 83                                         // 000000004FA0: BF880053 <print+0x30f0>
	v_mov_b32_e32 v12, 0                                       // 000000004FA4: 7E180280
	global_load_dwordx2 v[16:17], v12, s[8:9] offset:32 sc0 sc1// 000000004FA8: DE558020 1008000C
	global_load_dwordx2 v[4:5], v12, s[8:9] offset:40          // 000000004FB0: DC548028 0408000C
	v_mov_b32_e32 v14, s2                                      // 000000004FB8: 7E1C0202
	v_mov_b32_e32 v15, s3                                      // 000000004FBC: 7E1E0203
	s_waitcnt vmcnt(0)                                         // 000000004FC0: BF8C0F70
	v_readfirstlane_b32 s10, v4                                // 000000004FC4: 7E140504
	v_readfirstlane_b32 s11, v5                                // 000000004FC8: 7E160505
	s_and_b64 s[10:11], s[10:11], s[2:3]                       // 000000004FCC: 868A020A
	s_mul_i32 s11, s11, 24                                     // 000000004FD0: 920B980B
	s_mul_hi_u32 s12, s10, 24                                  // 000000004FD4: 960C980A
	s_mul_i32 s10, s10, 24                                     // 000000004FD8: 920A980A
	s_add_i32 s11, s12, s11                                    // 000000004FDC: 810B0B0C
	v_lshl_add_u64 v[8:9], v[8:9], 0, s[10:11]                 // 000000004FE0: D2080008 00290108
	global_store_dwordx2 v[8:9], v[16:17], off                 // 000000004FE8: DC748000 007F1008
	buffer_wbl2 sc0 sc1                                        // 000000004FF0: E0A0C000 00000000
	s_waitcnt vmcnt(0)                                         // 000000004FF8: BF8C0F70
	global_atomic_cmpswap_x2 v[6:7], v12, v[14:17], s[8:9] offset:32 sc0 sc1// 000000004FFC: DF858020 06080E0C
	s_waitcnt vmcnt(0)                                         // 000000005004: BF8C0F70
	v_cmp_ne_u64_e32 vcc, v[6:7], v[16:17]                     // 000000005008: 7DDA2106
	s_and_saveexec_b64 s[10:11], vcc                           // 00000000500C: BE8A206A
	s_cbranch_execz 17                                         // 000000005010: BF880011 <print+0x3058>
	s_mov_b64 s[12:13], 0                                      // 000000005014: BE8C0180
	s_sleep 1                                                  // 000000005018: BF8E0001
	global_store_dwordx2 v[8:9], v[6:7], off                   // 00000000501C: DC748000 007F0608
	v_mov_b32_e32 v4, s2                                       // 000000005024: 7E080202
	v_mov_b32_e32 v5, s3                                       // 000000005028: 7E0A0203
	buffer_wbl2 sc0 sc1                                        // 00000000502C: E0A0C000 00000000
	s_waitcnt vmcnt(0)                                         // 000000005034: BF8C0F70
	global_atomic_cmpswap_x2 v[4:5], v12, v[4:7], s[8:9] offset:32 sc0 sc1// 000000005038: DF858020 0408040C
	s_waitcnt vmcnt(0)                                         // 000000005040: BF8C0F70
	v_cmp_eq_u64_e32 vcc, v[4:5], v[6:7]                       // 000000005044: 7DD40D04
	s_or_b64 s[12:13], vcc, s[12:13]                           // 000000005048: 878C0C6A
	v_mov_b64_e32 v[6:7], v[4:5]                               // 00000000504C: 7E0C7104
	s_andn2_b64 exec, exec, s[12:13]                           // 000000005050: 89FE0C7E
	s_cbranch_execnz 65520                                     // 000000005054: BF89FFF0 <print+0x3018>
	s_or_b64 exec, exec, s[10:11]                              // 000000005058: 87FE0A7E
	v_mov_b32_e32 v7, 0                                        // 00000000505C: 7E0E0280
	global_load_dwordx2 v[4:5], v7, s[8:9] offset:16           // 000000005060: DC548010 04080007
	s_mov_b64 s[10:11], exec                                   // 000000005068: BE8A017E
	v_mbcnt_lo_u32_b32 v6, s10, 0                              // 00000000506C: D28C0006 0001000A
	v_mbcnt_hi_u32_b32 v6, s11, v6                             // 000000005074: D28D0006 00020C0B
	v_cmp_eq_u32_e32 vcc, 0, v6                                // 00000000507C: 7D940C80
	s_and_saveexec_b64 s[12:13], vcc                           // 000000005080: BE8C206A
	s_cbranch_execz 7                                          // 000000005084: BF880007 <print+0x30a4>
	s_bcnt1_i32_b64 s10, s[10:11]                              // 000000005088: BE8A0D0A
	v_mov_b32_e32 v6, s10                                      // 00000000508C: 7E0C020A
	buffer_wbl2 sc0 sc1                                        // 000000005090: E0A0C000 00000000
	s_waitcnt vmcnt(0)                                         // 000000005098: BF8C0F70
	global_atomic_add_x2 v[4:5], v[6:7], off offset:8 sc1      // 00000000509C: DF888008 007F0604
	s_or_b64 exec, exec, s[12:13]                              // 0000000050A4: 87FE0C7E
	s_waitcnt vmcnt(0)                                         // 0000000050A8: BF8C0F70
	global_load_dwordx2 v[6:7], v[4:5], off offset:16          // 0000000050AC: DC548010 067F0004
	s_waitcnt vmcnt(0)                                         // 0000000050B4: BF8C0F70
	v_cmp_eq_u64_e32 vcc, 0, v[6:7]                            // 0000000050B8: 7DD40C80
	s_cbranch_vccnz 12                                         // 0000000050BC: BF87000C <print+0x30f0>
	global_load_dword v4, v[4:5], off offset:24                // 0000000050C0: DC508018 047F0004
	v_mov_b32_e32 v5, 0                                        // 0000000050C8: 7E0A0280
	s_waitcnt vmcnt(0)                                         // 0000000050CC: BF8C0F70
	v_readfirstlane_b32 s10, v4                                // 0000000050D0: 7E140504
	s_and_b32 m0, s10, 0xffffff                                // 0000000050D4: 867CFF0A 00FFFFFF
	buffer_wbl2 sc0 sc1                                        // 0000000050DC: E0A0C000 00000000
	global_store_dwordx2 v[6:7], v[4:5], off sc0 sc1           // 0000000050E4: DE758000 007F0406
	s_sendmsg sendmsg(MSG_INTERRUPT)                           // 0000000050EC: BF900001
	s_or_b64 exec, exec, s[4:5]                                // 0000000050F0: 87FE047E
	v_lshl_add_u64 v[4:5], v[10:11], 0, v[30:31]               // 0000000050F4: D2080004 0479010A
	s_branch 8                                                 // 0000000050FC: BF820008 <print+0x3120>
	s_or_b64 exec, exec, s[4:5]                                // 000000005100: 87FE047E
	v_readfirstlane_b32 s4, v6                                 // 000000005104: 7E080506
	s_cmp_eq_u32 s4, 0                                         // 000000005108: BF068004
	s_cbranch_scc1 3                                           // 00000000510C: BF850003 <print+0x311c>
	s_sleep 1                                                  // 000000005110: BF8E0001
	s_cbranch_execnz 2                                         // 000000005114: BF890002 <print+0x3120>
	s_branch 11                                                // 000000005118: BF82000B <print+0x3148>
	s_branch 10                                                // 00000000511C: BF82000A <print+0x3148>
	v_mov_b32_e32 v6, 1                                        // 000000005120: 7E0C0281
	s_and_saveexec_b64 s[4:5], s[0:1]                          // 000000005124: BE842000
	s_cbranch_execz 65525                                      // 000000005128: BF88FFF5 <print+0x3100>
	global_load_dword v6, v[0:1], off offset:20 sc0 sc1        // 00000000512C: DE518014 067F0000
	s_waitcnt vmcnt(0)                                         // 000000005134: BF8C0F70
	buffer_inv sc0 sc1                                         // 000000005138: E0A4C000 00000000
	v_and_b32_e32 v6, 1, v6                                    // 000000005140: 260C0C81
	s_branch 65518                                             // 000000005144: BF82FFEE <print+0x3100>
	global_load_dwordx2 v[4:5], v[4:5], off                    // 000000005148: DC548000 047F0004
	s_and_saveexec_b64 s[4:5], s[0:1]                          // 000000005150: BE842000
	s_cbranch_execz 55                                         // 000000005154: BF880037 <print+0x3234>
	v_mov_b32_e32 v10, 0                                       // 000000005158: 7E140280
	global_load_dwordx2 v[0:1], v10, s[8:9] offset:40          // 00000000515C: DC548028 0008000A
	global_load_dwordx2 v[14:15], v10, s[8:9] offset:24 sc0 sc1// 000000005164: DE558018 0E08000A
	global_load_dwordx2 v[6:7], v10, s[8:9]                    // 00000000516C: DC548000 0608000A
	s_waitcnt vmcnt(2)                                         // 000000005174: BF8C0F72
	v_readfirstlane_b32 s10, v0                                // 000000005178: 7E140500
	v_readfirstlane_b32 s11, v1                                // 00000000517C: 7E160501
	s_add_u32 s12, s10, 1                                      // 000000005180: 800C810A
	s_addc_u32 s13, s11, 0                                     // 000000005184: 820D800B
	s_add_u32 s0, s12, s2                                      // 000000005188: 8000020C
	s_addc_u32 s1, s13, s3                                     // 00000000518C: 8201030D
	s_cmp_eq_u64 s[0:1], 0                                     // 000000005190: BF128000
	s_cselect_b32 s1, s13, s1                                  // 000000005194: 8501010D
	s_cselect_b32 s0, s12, s0                                  // 000000005198: 8500000C
	s_and_b64 s[2:3], s[0:1], s[10:11]                         // 00000000519C: 86820A00
	s_mul_i32 s3, s3, 24                                       // 0000000051A0: 92039803
	s_mul_hi_u32 s10, s2, 24                                   // 0000000051A4: 960A9802
	s_mul_i32 s2, s2, 24                                       // 0000000051A8: 92029802
	s_add_i32 s3, s10, s3                                      // 0000000051AC: 8103030A
	s_waitcnt vmcnt(0)                                         // 0000000051B0: BF8C0F70
	v_lshl_add_u64 v[0:1], v[6:7], 0, s[2:3]                   // 0000000051B4: D2080000 00090106
	v_mov_b32_e32 v12, s0                                      // 0000000051BC: 7E180200
	global_store_dwordx2 v[0:1], v[14:15], off                 // 0000000051C0: DC748000 007F0E00
	v_mov_b32_e32 v13, s1                                      // 0000000051C8: 7E1A0201
	buffer_wbl2 sc0 sc1                                        // 0000000051CC: E0A0C000 00000000
	s_waitcnt vmcnt(0)                                         // 0000000051D4: BF8C0F70
	global_atomic_cmpswap_x2 v[8:9], v10, v[12:15], s[8:9] offset:24 sc0 sc1// 0000000051D8: DF858018 08080C0A
	s_mov_b64 s[2:3], 0                                        // 0000000051E0: BE820180
	s_waitcnt vmcnt(0)                                         // 0000000051E4: BF8C0F70
	v_cmp_ne_u64_e32 vcc, v[8:9], v[14:15]                     // 0000000051E8: 7DDA1D08
	s_and_b64 exec, exec, vcc                                  // 0000000051EC: 86FE6A7E
	s_cbranch_execz 16                                         // 0000000051F0: BF880010 <print+0x3234>
	s_sleep 1                                                  // 0000000051F4: BF8E0001
	global_store_dwordx2 v[0:1], v[8:9], off                   // 0000000051F8: DC748000 007F0800
	v_mov_b32_e32 v6, s0                                       // 000000005200: 7E0C0200
	v_mov_b32_e32 v7, s1                                       // 000000005204: 7E0E0201
	buffer_wbl2 sc0 sc1                                        // 000000005208: E0A0C000 00000000
	s_waitcnt vmcnt(0)                                         // 000000005210: BF8C0F70
	global_atomic_cmpswap_x2 v[6:7], v10, v[6:9], s[8:9] offset:24 sc0 sc1// 000000005214: DF858018 0608060A
	s_waitcnt vmcnt(0)                                         // 00000000521C: BF8C0F70
	v_cmp_eq_u64_e32 vcc, v[6:7], v[8:9]                       // 000000005220: 7DD41106
	s_or_b64 s[2:3], vcc, s[2:3]                               // 000000005224: 8782026A
	v_mov_b64_e32 v[8:9], v[6:7]                               // 000000005228: 7E107106
	s_andn2_b64 exec, exec, s[2:3]                             // 00000000522C: 89FE027E
	s_cbranch_execnz 65520                                     // 000000005230: BF89FFF0 <print+0x31f4>
	s_or_b64 exec, exec, s[4:5]                                // 000000005234: 87FE047E
	v_readfirstlane_b32 s0, v36                                // 000000005238: 7E000524
	v_mov_b64_e32 v[0:1], 0                                    // 00000000523C: 7E007080
	s_nop 0                                                    // 000000005240: BF800000
	v_cmp_eq_u32_e64 s[0:1], s0, v36                           // 000000005244: D0CA0000 00024800
	s_and_saveexec_b64 s[2:3], s[0:1]                          // 00000000524C: BE822000
	s_cbranch_execz 65                                         // 000000005250: BF880041 <print+0x3358>
	v_mov_b32_e32 v6, 0                                        // 000000005254: 7E0C0280
	global_load_dwordx2 v[10:11], v6, s[8:9] offset:24 sc0 sc1 // 000000005258: DE558018 0A080006
	s_waitcnt vmcnt(0)                                         // 000000005260: BF8C0F70
	buffer_inv sc0 sc1                                         // 000000005264: E0A4C000 00000000
	global_load_dwordx2 v[0:1], v6, s[8:9] offset:40           // 00000000526C: DC548028 00080006
	global_load_dwordx2 v[8:9], v6, s[8:9]                     // 000000005274: DC548000 08080006
	s_waitcnt vmcnt(1)                                         // 00000000527C: BF8C0F71
	v_and_b32_e32 v0, v0, v10                                  // 000000005280: 26001500
	v_and_b32_e32 v1, v1, v11                                  // 000000005284: 26021701
	v_mul_lo_u32 v1, v1, 24                                    // 000000005288: D2850001 00013101
	v_mul_hi_u32 v7, v0, 24                                    // 000000005290: D2860007 00013100
	v_add_u32_e32 v1, v7, v1                                   // 000000005298: 68020307
	v_mul_lo_u32 v0, v0, 24                                    // 00000000529C: D2850000 00013100
	s_waitcnt vmcnt(0)                                         // 0000000052A4: BF8C0F70
	v_lshl_add_u64 v[0:1], v[8:9], 0, v[0:1]                   // 0000000052A8: D2080000 04010108
	global_load_dwordx2 v[8:9], v[0:1], off sc0 sc1            // 0000000052B0: DE558000 087F0000
	s_waitcnt vmcnt(0)                                         // 0000000052B8: BF8C0F70
	global_atomic_cmpswap_x2 v[0:1], v6, v[8:11], s[8:9] offset:24 sc0 sc1// 0000000052BC: DF858018 00080806
	s_waitcnt vmcnt(0)                                         // 0000000052C4: BF8C0F70
	buffer_inv sc0 sc1                                         // 0000000052C8: E0A4C000 00000000
	v_cmp_ne_u64_e32 vcc, v[0:1], v[10:11]                     // 0000000052D0: 7DDA1500
	s_and_saveexec_b64 s[4:5], vcc                             // 0000000052D4: BE84206A
	s_cbranch_execz 30                                         // 0000000052D8: BF88001E <print+0x3354>
	s_mov_b64 s[10:11], 0                                      // 0000000052DC: BE8A0180
	s_sleep 1                                                  // 0000000052E0: BF8E0001
	global_load_dwordx2 v[8:9], v6, s[8:9] offset:40           // 0000000052E4: DC548028 08080006
	global_load_dwordx2 v[12:13], v6, s[8:9]                   // 0000000052EC: DC548000 0C080006
	v_mov_b64_e32 v[10:11], v[0:1]                             // 0000000052F4: 7E147100
	s_waitcnt vmcnt(1)                                         // 0000000052F8: BF8C0F71
	v_and_b32_e32 v0, v8, v10                                  // 0000000052FC: 26001508
	s_waitcnt vmcnt(0)                                         // 000000005300: BF8C0F70
	v_mad_u64_u32 v[0:1], s[12:13], v0, 24, v[12:13]           // 000000005304: D1E80C00 04313100
	v_and_b32_e32 v7, v9, v11                                  // 00000000530C: 260E1709
	v_mov_b32_e32 v8, v1                                       // 000000005310: 7E100301
	v_mad_u64_u32 v[8:9], s[12:13], v7, 24, v[8:9]             // 000000005314: D1E80C08 04213107
	v_mov_b32_e32 v1, v8                                       // 00000000531C: 7E020308
	global_load_dwordx2 v[8:9], v[0:1], off sc0 sc1            // 000000005320: DE558000 087F0000
	s_waitcnt vmcnt(0)                                         // 000000005328: BF8C0F70
	global_atomic_cmpswap_x2 v[0:1], v6, v[8:11], s[8:9] offset:24 sc0 sc1// 00000000532C: DF858018 00080806
	s_waitcnt vmcnt(0)                                         // 000000005334: BF8C0F70
	buffer_inv sc0 sc1                                         // 000000005338: E0A4C000 00000000
	v_cmp_eq_u64_e32 vcc, v[0:1], v[10:11]                     // 000000005340: 7DD41500
	s_or_b64 s[10:11], vcc, s[10:11]                           // 000000005344: 878A0A6A
	s_andn2_b64 exec, exec, s[10:11]                           // 000000005348: 89FE0A7E
	s_cbranch_execnz 65508                                     // 00000000534C: BF89FFE4 <print+0x32e0>
	s_or_b64 exec, exec, s[10:11]                              // 000000005350: 87FE0A7E
	s_or_b64 exec, exec, s[4:5]                                // 000000005354: 87FE047E
	s_or_b64 exec, exec, s[2:3]                                // 000000005358: 87FE027E
	v_mov_b32_e32 v31, 0                                       // 00000000535C: 7E3E0280
	global_load_dwordx2 v[6:7], v31, s[8:9] offset:40          // 000000005360: DC548028 0608001F
	global_load_dwordx4 v[8:11], v31, s[8:9]                   // 000000005368: DC5C8000 0808001F
	v_readfirstlane_b32 s3, v1                                 // 000000005370: 7E060501
	v_readfirstlane_b32 s2, v0                                 // 000000005374: 7E040500
	s_mov_b64 s[4:5], exec                                     // 000000005378: BE84017E
	s_waitcnt vmcnt(1)                                         // 00000000537C: BF8C0F71
	v_readfirstlane_b32 s10, v6                                // 000000005380: 7E140506
	v_readfirstlane_b32 s11, v7                                // 000000005384: 7E160507
	s_and_b64 s[10:11], s[10:11], s[2:3]                       // 000000005388: 868A020A
	s_mul_i32 s12, s11, 24                                     // 00000000538C: 920C980B
	s_mul_hi_u32 s13, s10, 24                                  // 000000005390: 960D980A
	s_add_i32 s13, s13, s12                                    // 000000005394: 810D0C0D
	s_mul_i32 s12, s10, 24                                     // 000000005398: 920C980A
	s_waitcnt vmcnt(0)                                         // 00000000539C: BF8C0F70
	v_lshl_add_u64 v[0:1], v[8:9], 0, s[12:13]                 // 0000000053A0: D2080000 00310108
	s_and_saveexec_b64 s[12:13], s[0:1]                        // 0000000053A8: BE8C2000
	s_cbranch_execz 5                                          // 0000000053AC: BF880005 <print+0x33c4>
	v_mov_b64_e32 v[12:13], s[4:5]                             // 0000000053B0: 7E187004
	v_mov_b32_e32 v14, 2                                       // 0000000053B4: 7E1C0282
	v_mov_b32_e32 v15, 1                                       // 0000000053B8: 7E1E0281
	global_store_dwordx4 v[0:1], v[12:15], off offset:8        // 0000000053BC: DC7C8008 007F0C00
	s_or_b64 exec, exec, s[12:13]                              // 0000000053C4: 87FE0C7E
	s_lshl_b64 s[4:5], s[10:11], 12                            // 0000000053C8: 8E848C0A
	v_lshl_add_u64 v[10:11], v[10:11], 0, s[4:5]               // 0000000053CC: D208000A 0011010A
	s_movk_i32 s4, 0xff1f                                      // 0000000053D4: B004FF1F
	v_and_or_b32 v4, v4, s4, 32                                // 0000000053D8: D2010004 02800904
	s_mov_b32 s4, 0x10001                                      // 0000000053E0: BE8400FF 00010001
	v_mad_i64_i32 v[6:7], s[4:5], v2, s4, 0                    // 0000000053E8: D1E90406 02000902
	s_mov_b32 s12, 0                                           // 0000000053F0: BE8C0080
	v_readfirstlane_b32 s4, v10                                // 0000000053F4: 7E08050A
	v_readfirstlane_b32 s5, v11                                // 0000000053F8: 7E0A050B
	s_mov_b32 s13, s12                                         // 0000000053FC: BE8D000C
	s_mov_b32 s14, s12                                         // 000000005400: BE8E000C
	s_mov_b32 s15, s12                                         // 000000005404: BE8F000C
	s_nop 1                                                    // 000000005408: BF800001
	global_store_dwordx4 v30, v[4:7], s[4:5]                   // 00000000540C: DC7C8000 0004041E
	s_nop 1                                                    // 000000005414: BF800001
	v_mov_b64_e32 v[4:5], s[12:13]                             // 000000005418: 7E08700C
	v_mov_b64_e32 v[6:7], s[14:15]                             // 00000000541C: 7E0C700E
	global_store_dwordx4 v30, v[4:7], s[4:5] offset:16         // 000000005420: DC7C8010 0004041E
	global_store_dwordx4 v30, v[4:7], s[4:5] offset:32         // 000000005428: DC7C8020 0004041E
	global_store_dwordx4 v30, v[4:7], s[4:5] offset:48         // 000000005430: DC7C8030 0004041E
	s_and_saveexec_b64 s[4:5], s[0:1]                          // 000000005438: BE842000
	s_cbranch_execz 83                                         // 00000000543C: BF880053 <print+0x358c>
	v_mov_b32_e32 v12, 0                                       // 000000005440: 7E180280
	global_load_dwordx2 v[16:17], v12, s[8:9] offset:32 sc0 sc1// 000000005444: DE558020 1008000C
	global_load_dwordx2 v[4:5], v12, s[8:9] offset:40          // 00000000544C: DC548028 0408000C
	v_mov_b32_e32 v14, s2                                      // 000000005454: 7E1C0202
	v_mov_b32_e32 v15, s3                                      // 000000005458: 7E1E0203
	s_waitcnt vmcnt(0)                                         // 00000000545C: BF8C0F70
	v_readfirstlane_b32 s10, v4                                // 000000005460: 7E140504
	v_readfirstlane_b32 s11, v5                                // 000000005464: 7E160505
	s_and_b64 s[10:11], s[10:11], s[2:3]                       // 000000005468: 868A020A
	s_mul_i32 s11, s11, 24                                     // 00000000546C: 920B980B
	s_mul_hi_u32 s12, s10, 24                                  // 000000005470: 960C980A
	s_mul_i32 s10, s10, 24                                     // 000000005474: 920A980A
	s_add_i32 s11, s12, s11                                    // 000000005478: 810B0B0C
	v_lshl_add_u64 v[8:9], v[8:9], 0, s[10:11]                 // 00000000547C: D2080008 00290108
	global_store_dwordx2 v[8:9], v[16:17], off                 // 000000005484: DC748000 007F1008
	buffer_wbl2 sc0 sc1                                        // 00000000548C: E0A0C000 00000000
	s_waitcnt vmcnt(0)                                         // 000000005494: BF8C0F70
	global_atomic_cmpswap_x2 v[6:7], v12, v[14:17], s[8:9] offset:32 sc0 sc1// 000000005498: DF858020 06080E0C
	s_waitcnt vmcnt(0)                                         // 0000000054A0: BF8C0F70
	v_cmp_ne_u64_e32 vcc, v[6:7], v[16:17]                     // 0000000054A4: 7DDA2106
	s_and_saveexec_b64 s[10:11], vcc                           // 0000000054A8: BE8A206A
	s_cbranch_execz 17                                         // 0000000054AC: BF880011 <print+0x34f4>
	s_mov_b64 s[12:13], 0                                      // 0000000054B0: BE8C0180
	s_sleep 1                                                  // 0000000054B4: BF8E0001
	global_store_dwordx2 v[8:9], v[6:7], off                   // 0000000054B8: DC748000 007F0608
	v_mov_b32_e32 v4, s2                                       // 0000000054C0: 7E080202
	v_mov_b32_e32 v5, s3                                       // 0000000054C4: 7E0A0203
	buffer_wbl2 sc0 sc1                                        // 0000000054C8: E0A0C000 00000000
	s_waitcnt vmcnt(0)                                         // 0000000054D0: BF8C0F70
	global_atomic_cmpswap_x2 v[4:5], v12, v[4:7], s[8:9] offset:32 sc0 sc1// 0000000054D4: DF858020 0408040C
	s_waitcnt vmcnt(0)                                         // 0000000054DC: BF8C0F70
	v_cmp_eq_u64_e32 vcc, v[4:5], v[6:7]                       // 0000000054E0: 7DD40D04
	s_or_b64 s[12:13], vcc, s[12:13]                           // 0000000054E4: 878C0C6A
	v_mov_b64_e32 v[6:7], v[4:5]                               // 0000000054E8: 7E0C7104
	s_andn2_b64 exec, exec, s[12:13]                           // 0000000054EC: 89FE0C7E
	s_cbranch_execnz 65520                                     // 0000000054F0: BF89FFF0 <print+0x34b4>
	s_or_b64 exec, exec, s[10:11]                              // 0000000054F4: 87FE0A7E
	v_mov_b32_e32 v7, 0                                        // 0000000054F8: 7E0E0280
	global_load_dwordx2 v[4:5], v7, s[8:9] offset:16           // 0000000054FC: DC548010 04080007
	s_mov_b64 s[10:11], exec                                   // 000000005504: BE8A017E
	v_mbcnt_lo_u32_b32 v6, s10, 0                              // 000000005508: D28C0006 0001000A
	v_mbcnt_hi_u32_b32 v6, s11, v6                             // 000000005510: D28D0006 00020C0B
	v_cmp_eq_u32_e32 vcc, 0, v6                                // 000000005518: 7D940C80
	s_and_saveexec_b64 s[12:13], vcc                           // 00000000551C: BE8C206A
	s_cbranch_execz 7                                          // 000000005520: BF880007 <print+0x3540>
	s_bcnt1_i32_b64 s10, s[10:11]                              // 000000005524: BE8A0D0A
	v_mov_b32_e32 v6, s10                                      // 000000005528: 7E0C020A
	buffer_wbl2 sc0 sc1                                        // 00000000552C: E0A0C000 00000000
	s_waitcnt vmcnt(0)                                         // 000000005534: BF8C0F70
	global_atomic_add_x2 v[4:5], v[6:7], off offset:8 sc1      // 000000005538: DF888008 007F0604
	s_or_b64 exec, exec, s[12:13]                              // 000000005540: 87FE0C7E
	s_waitcnt vmcnt(0)                                         // 000000005544: BF8C0F70
	global_load_dwordx2 v[6:7], v[4:5], off offset:16          // 000000005548: DC548010 067F0004
	s_waitcnt vmcnt(0)                                         // 000000005550: BF8C0F70
	v_cmp_eq_u64_e32 vcc, 0, v[6:7]                            // 000000005554: 7DD40C80
	s_cbranch_vccnz 12                                         // 000000005558: BF87000C <print+0x358c>
	global_load_dword v4, v[4:5], off offset:24                // 00000000555C: DC508018 047F0004
	v_mov_b32_e32 v5, 0                                        // 000000005564: 7E0A0280
	s_waitcnt vmcnt(0)                                         // 000000005568: BF8C0F70
	v_readfirstlane_b32 s10, v4                                // 00000000556C: 7E140504
	s_and_b32 m0, s10, 0xffffff                                // 000000005570: 867CFF0A 00FFFFFF
	buffer_wbl2 sc0 sc1                                        // 000000005578: E0A0C000 00000000
	global_store_dwordx2 v[6:7], v[4:5], off sc0 sc1           // 000000005580: DE758000 007F0406
	s_sendmsg sendmsg(MSG_INTERRUPT)                           // 000000005588: BF900001
	s_or_b64 exec, exec, s[4:5]                                // 00000000558C: 87FE047E
	v_lshl_add_u64 v[4:5], v[10:11], 0, v[30:31]               // 000000005590: D2080004 0479010A
	s_branch 8                                                 // 000000005598: BF820008 <print+0x35bc>
	s_or_b64 exec, exec, s[4:5]                                // 00000000559C: 87FE047E
	v_readfirstlane_b32 s4, v6                                 // 0000000055A0: 7E080506
	s_cmp_eq_u32 s4, 0                                         // 0000000055A4: BF068004
	s_cbranch_scc1 3                                           // 0000000055A8: BF850003 <print+0x35b8>
	s_sleep 1                                                  // 0000000055AC: BF8E0001
	s_cbranch_execnz 2                                         // 0000000055B0: BF890002 <print+0x35bc>
	s_branch 11                                                // 0000000055B4: BF82000B <print+0x35e4>
	s_branch 10                                                // 0000000055B8: BF82000A <print+0x35e4>
	v_mov_b32_e32 v6, 1                                        // 0000000055BC: 7E0C0281
	s_and_saveexec_b64 s[4:5], s[0:1]                          // 0000000055C0: BE842000
	s_cbranch_execz 65525                                      // 0000000055C4: BF88FFF5 <print+0x359c>
	global_load_dword v6, v[0:1], off offset:20 sc0 sc1        // 0000000055C8: DE518014 067F0000
	s_waitcnt vmcnt(0)                                         // 0000000055D0: BF8C0F70
	buffer_inv sc0 sc1                                         // 0000000055D4: E0A4C000 00000000
	v_and_b32_e32 v6, 1, v6                                    // 0000000055DC: 260C0C81
	s_branch 65518                                             // 0000000055E0: BF82FFEE <print+0x359c>
	global_load_dwordx2 v[4:5], v[4:5], off                    // 0000000055E4: DC548000 047F0004
	s_and_saveexec_b64 s[4:5], s[0:1]                          // 0000000055EC: BE842000
	s_cbranch_execz 55                                         // 0000000055F0: BF880037 <print+0x36d0>
	v_mov_b32_e32 v10, 0                                       // 0000000055F4: 7E140280
	global_load_dwordx2 v[0:1], v10, s[8:9] offset:40          // 0000000055F8: DC548028 0008000A
	global_load_dwordx2 v[14:15], v10, s[8:9] offset:24 sc0 sc1// 000000005600: DE558018 0E08000A
	global_load_dwordx2 v[6:7], v10, s[8:9]                    // 000000005608: DC548000 0608000A
	s_waitcnt vmcnt(2)                                         // 000000005610: BF8C0F72
	v_readfirstlane_b32 s10, v0                                // 000000005614: 7E140500
	v_readfirstlane_b32 s11, v1                                // 000000005618: 7E160501
	s_add_u32 s12, s10, 1                                      // 00000000561C: 800C810A
	s_addc_u32 s13, s11, 0                                     // 000000005620: 820D800B
	s_add_u32 s0, s12, s2                                      // 000000005624: 8000020C
	s_addc_u32 s1, s13, s3                                     // 000000005628: 8201030D
	s_cmp_eq_u64 s[0:1], 0                                     // 00000000562C: BF128000
	s_cselect_b32 s1, s13, s1                                  // 000000005630: 8501010D
	s_cselect_b32 s0, s12, s0                                  // 000000005634: 8500000C
	s_and_b64 s[2:3], s[0:1], s[10:11]                         // 000000005638: 86820A00
	s_mul_i32 s3, s3, 24                                       // 00000000563C: 92039803
	s_mul_hi_u32 s10, s2, 24                                   // 000000005640: 960A9802
	s_mul_i32 s2, s2, 24                                       // 000000005644: 92029802
	s_add_i32 s3, s10, s3                                      // 000000005648: 8103030A
	s_waitcnt vmcnt(0)                                         // 00000000564C: BF8C0F70
	v_lshl_add_u64 v[0:1], v[6:7], 0, s[2:3]                   // 000000005650: D2080000 00090106
	v_mov_b32_e32 v12, s0                                      // 000000005658: 7E180200
	global_store_dwordx2 v[0:1], v[14:15], off                 // 00000000565C: DC748000 007F0E00
	v_mov_b32_e32 v13, s1                                      // 000000005664: 7E1A0201
	buffer_wbl2 sc0 sc1                                        // 000000005668: E0A0C000 00000000
	s_waitcnt vmcnt(0)                                         // 000000005670: BF8C0F70
	global_atomic_cmpswap_x2 v[8:9], v10, v[12:15], s[8:9] offset:24 sc0 sc1// 000000005674: DF858018 08080C0A
	s_mov_b64 s[2:3], 0                                        // 00000000567C: BE820180
	s_waitcnt vmcnt(0)                                         // 000000005680: BF8C0F70
	v_cmp_ne_u64_e32 vcc, v[8:9], v[14:15]                     // 000000005684: 7DDA1D08
	s_and_b64 exec, exec, vcc                                  // 000000005688: 86FE6A7E
	s_cbranch_execz 16                                         // 00000000568C: BF880010 <print+0x36d0>
	s_sleep 1                                                  // 000000005690: BF8E0001
	global_store_dwordx2 v[0:1], v[8:9], off                   // 000000005694: DC748000 007F0800
	v_mov_b32_e32 v6, s0                                       // 00000000569C: 7E0C0200
	v_mov_b32_e32 v7, s1                                       // 0000000056A0: 7E0E0201
	buffer_wbl2 sc0 sc1                                        // 0000000056A4: E0A0C000 00000000
	s_waitcnt vmcnt(0)                                         // 0000000056AC: BF8C0F70
	global_atomic_cmpswap_x2 v[6:7], v10, v[6:9], s[8:9] offset:24 sc0 sc1// 0000000056B0: DF858018 0608060A
	s_waitcnt vmcnt(0)                                         // 0000000056B8: BF8C0F70
	v_cmp_eq_u64_e32 vcc, v[6:7], v[8:9]                       // 0000000056BC: 7DD41106
	s_or_b64 s[2:3], vcc, s[2:3]                               // 0000000056C0: 8782026A
	v_mov_b64_e32 v[8:9], v[6:7]                               // 0000000056C4: 7E107106
	s_andn2_b64 exec, exec, s[2:3]                             // 0000000056C8: 89FE027E
	s_cbranch_execnz 65520                                     // 0000000056CC: BF89FFF0 <print+0x3690>
	s_or_b64 exec, exec, s[4:5]                                // 0000000056D0: 87FE047E
	v_readfirstlane_b32 s0, v36                                // 0000000056D4: 7E000524
	v_mov_b64_e32 v[0:1], 0                                    // 0000000056D8: 7E007080
	s_nop 0                                                    // 0000000056DC: BF800000
	v_cmp_eq_u32_e64 s[0:1], s0, v36                           // 0000000056E0: D0CA0000 00024800
	s_and_saveexec_b64 s[2:3], s[0:1]                          // 0000000056E8: BE822000
	s_cbranch_execz 65                                         // 0000000056EC: BF880041 <print+0x37f4>
	v_mov_b32_e32 v6, 0                                        // 0000000056F0: 7E0C0280
	global_load_dwordx2 v[10:11], v6, s[8:9] offset:24 sc0 sc1 // 0000000056F4: DE558018 0A080006
	s_waitcnt vmcnt(0)                                         // 0000000056FC: BF8C0F70
	buffer_inv sc0 sc1                                         // 000000005700: E0A4C000 00000000
	global_load_dwordx2 v[0:1], v6, s[8:9] offset:40           // 000000005708: DC548028 00080006
	global_load_dwordx2 v[8:9], v6, s[8:9]                     // 000000005710: DC548000 08080006
	s_waitcnt vmcnt(1)                                         // 000000005718: BF8C0F71
	v_and_b32_e32 v0, v0, v10                                  // 00000000571C: 26001500
	v_and_b32_e32 v1, v1, v11                                  // 000000005720: 26021701
	v_mul_lo_u32 v1, v1, 24                                    // 000000005724: D2850001 00013101
	v_mul_hi_u32 v7, v0, 24                                    // 00000000572C: D2860007 00013100
	v_add_u32_e32 v1, v7, v1                                   // 000000005734: 68020307
	v_mul_lo_u32 v0, v0, 24                                    // 000000005738: D2850000 00013100
	s_waitcnt vmcnt(0)                                         // 000000005740: BF8C0F70
	v_lshl_add_u64 v[0:1], v[8:9], 0, v[0:1]                   // 000000005744: D2080000 04010108
	global_load_dwordx2 v[8:9], v[0:1], off sc0 sc1            // 00000000574C: DE558000 087F0000
	s_waitcnt vmcnt(0)                                         // 000000005754: BF8C0F70
	global_atomic_cmpswap_x2 v[0:1], v6, v[8:11], s[8:9] offset:24 sc0 sc1// 000000005758: DF858018 00080806
	s_waitcnt vmcnt(0)                                         // 000000005760: BF8C0F70
	buffer_inv sc0 sc1                                         // 000000005764: E0A4C000 00000000
	v_cmp_ne_u64_e32 vcc, v[0:1], v[10:11]                     // 00000000576C: 7DDA1500
	s_and_saveexec_b64 s[4:5], vcc                             // 000000005770: BE84206A
	s_cbranch_execz 30                                         // 000000005774: BF88001E <print+0x37f0>
	s_mov_b64 s[10:11], 0                                      // 000000005778: BE8A0180
	s_sleep 1                                                  // 00000000577C: BF8E0001
	global_load_dwordx2 v[8:9], v6, s[8:9] offset:40           // 000000005780: DC548028 08080006
	global_load_dwordx2 v[12:13], v6, s[8:9]                   // 000000005788: DC548000 0C080006
	v_mov_b64_e32 v[10:11], v[0:1]                             // 000000005790: 7E147100
	s_waitcnt vmcnt(1)                                         // 000000005794: BF8C0F71
	v_and_b32_e32 v0, v8, v10                                  // 000000005798: 26001508
	s_waitcnt vmcnt(0)                                         // 00000000579C: BF8C0F70
	v_mad_u64_u32 v[0:1], s[12:13], v0, 24, v[12:13]           // 0000000057A0: D1E80C00 04313100
	v_and_b32_e32 v7, v9, v11                                  // 0000000057A8: 260E1709
	v_mov_b32_e32 v8, v1                                       // 0000000057AC: 7E100301
	v_mad_u64_u32 v[8:9], s[12:13], v7, 24, v[8:9]             // 0000000057B0: D1E80C08 04213107
	v_mov_b32_e32 v1, v8                                       // 0000000057B8: 7E020308
	global_load_dwordx2 v[8:9], v[0:1], off sc0 sc1            // 0000000057BC: DE558000 087F0000
	s_waitcnt vmcnt(0)                                         // 0000000057C4: BF8C0F70
	global_atomic_cmpswap_x2 v[0:1], v6, v[8:11], s[8:9] offset:24 sc0 sc1// 0000000057C8: DF858018 00080806
	s_waitcnt vmcnt(0)                                         // 0000000057D0: BF8C0F70
	buffer_inv sc0 sc1                                         // 0000000057D4: E0A4C000 00000000
	v_cmp_eq_u64_e32 vcc, v[0:1], v[10:11]                     // 0000000057DC: 7DD41500
	s_or_b64 s[10:11], vcc, s[10:11]                           // 0000000057E0: 878A0A6A
	s_andn2_b64 exec, exec, s[10:11]                           // 0000000057E4: 89FE0A7E
	s_cbranch_execnz 65508                                     // 0000000057E8: BF89FFE4 <print+0x377c>
	s_or_b64 exec, exec, s[10:11]                              // 0000000057EC: 87FE0A7E
	s_or_b64 exec, exec, s[4:5]                                // 0000000057F0: 87FE047E
	s_or_b64 exec, exec, s[2:3]                                // 0000000057F4: 87FE027E
	v_mov_b32_e32 v31, 0                                       // 0000000057F8: 7E3E0280
	global_load_dwordx2 v[6:7], v31, s[8:9] offset:40          // 0000000057FC: DC548028 0608001F
	global_load_dwordx4 v[8:11], v31, s[8:9]                   // 000000005804: DC5C8000 0808001F
	v_readfirstlane_b32 s3, v1                                 // 00000000580C: 7E060501
	v_readfirstlane_b32 s2, v0                                 // 000000005810: 7E040500
	s_mov_b64 s[4:5], exec                                     // 000000005814: BE84017E
	s_waitcnt vmcnt(1)                                         // 000000005818: BF8C0F71
	v_readfirstlane_b32 s10, v6                                // 00000000581C: 7E140506
	v_readfirstlane_b32 s11, v7                                // 000000005820: 7E160507
	s_and_b64 s[10:11], s[10:11], s[2:3]                       // 000000005824: 868A020A
	s_mul_i32 s12, s11, 24                                     // 000000005828: 920C980B
	s_mul_hi_u32 s13, s10, 24                                  // 00000000582C: 960D980A
	s_add_i32 s13, s13, s12                                    // 000000005830: 810D0C0D
	s_mul_i32 s12, s10, 24                                     // 000000005834: 920C980A
	s_waitcnt vmcnt(0)                                         // 000000005838: BF8C0F70
	v_lshl_add_u64 v[0:1], v[8:9], 0, s[12:13]                 // 00000000583C: D2080000 00310108
	s_and_saveexec_b64 s[12:13], s[0:1]                        // 000000005844: BE8C2000
	s_cbranch_execz 5                                          // 000000005848: BF880005 <print+0x3860>
	v_mov_b64_e32 v[12:13], s[4:5]                             // 00000000584C: 7E187004
	v_mov_b32_e32 v14, 2                                       // 000000005850: 7E1C0282
	v_mov_b32_e32 v15, 1                                       // 000000005854: 7E1E0281
	global_store_dwordx4 v[0:1], v[12:15], off offset:8        // 000000005858: DC7C8008 007F0C00
	s_or_b64 exec, exec, s[12:13]                              // 000000005860: 87FE0C7E
	s_lshl_b64 s[4:5], s[10:11], 12                            // 000000005864: 8E848C0A
	v_lshl_add_u64 v[10:11], v[10:11], 0, s[4:5]               // 000000005868: D208000A 0011010A
	s_movk_i32 s4, 0xff1f                                      // 000000005870: B004FF1F
	s_mov_b32 s12, 0                                           // 000000005874: BE8C0080
	v_and_or_b32 v4, v4, s4, 32                                // 000000005878: D2010004 02800904
	v_mov_b32_e32 v6, 4                                        // 000000005880: 7E0C0284
	v_mov_b32_e32 v7, v31                                      // 000000005884: 7E0E031F
	v_readfirstlane_b32 s4, v10                                // 000000005888: 7E08050A
	v_readfirstlane_b32 s5, v11                                // 00000000588C: 7E0A050B
	s_mov_b32 s13, s12                                         // 000000005890: BE8D000C
	s_mov_b32 s14, s12                                         // 000000005894: BE8E000C
	s_mov_b32 s15, s12                                         // 000000005898: BE8F000C
	s_nop 1                                                    // 00000000589C: BF800001
	global_store_dwordx4 v30, v[4:7], s[4:5]                   // 0000000058A0: DC7C8000 0004041E
	s_nop 1                                                    // 0000000058A8: BF800001
	v_mov_b64_e32 v[4:5], s[12:13]                             // 0000000058AC: 7E08700C
	v_mov_b64_e32 v[6:7], s[14:15]                             // 0000000058B0: 7E0C700E
	global_store_dwordx4 v30, v[4:7], s[4:5] offset:16         // 0000000058B4: DC7C8010 0004041E
	global_store_dwordx4 v30, v[4:7], s[4:5] offset:32         // 0000000058BC: DC7C8020 0004041E
	global_store_dwordx4 v30, v[4:7], s[4:5] offset:48         // 0000000058C4: DC7C8030 0004041E
	s_and_saveexec_b64 s[4:5], s[0:1]                          // 0000000058CC: BE842000
	s_cbranch_execz 83                                         // 0000000058D0: BF880053 <print+0x3a20>
	v_mov_b32_e32 v12, 0                                       // 0000000058D4: 7E180280
	global_load_dwordx2 v[16:17], v12, s[8:9] offset:32 sc0 sc1// 0000000058D8: DE558020 1008000C
	global_load_dwordx2 v[4:5], v12, s[8:9] offset:40          // 0000000058E0: DC548028 0408000C
	v_mov_b32_e32 v14, s2                                      // 0000000058E8: 7E1C0202
	v_mov_b32_e32 v15, s3                                      // 0000000058EC: 7E1E0203
	s_waitcnt vmcnt(0)                                         // 0000000058F0: BF8C0F70
	v_readfirstlane_b32 s10, v4                                // 0000000058F4: 7E140504
	v_readfirstlane_b32 s11, v5                                // 0000000058F8: 7E160505
	s_and_b64 s[10:11], s[10:11], s[2:3]                       // 0000000058FC: 868A020A
	s_mul_i32 s11, s11, 24                                     // 000000005900: 920B980B
	s_mul_hi_u32 s12, s10, 24                                  // 000000005904: 960C980A
	s_mul_i32 s10, s10, 24                                     // 000000005908: 920A980A
	s_add_i32 s11, s12, s11                                    // 00000000590C: 810B0B0C
	v_lshl_add_u64 v[8:9], v[8:9], 0, s[10:11]                 // 000000005910: D2080008 00290108
	global_store_dwordx2 v[8:9], v[16:17], off                 // 000000005918: DC748000 007F1008
	buffer_wbl2 sc0 sc1                                        // 000000005920: E0A0C000 00000000
	s_waitcnt vmcnt(0)                                         // 000000005928: BF8C0F70
	global_atomic_cmpswap_x2 v[6:7], v12, v[14:17], s[8:9] offset:32 sc0 sc1// 00000000592C: DF858020 06080E0C
	s_waitcnt vmcnt(0)                                         // 000000005934: BF8C0F70
	v_cmp_ne_u64_e32 vcc, v[6:7], v[16:17]                     // 000000005938: 7DDA2106
	s_and_saveexec_b64 s[10:11], vcc                           // 00000000593C: BE8A206A
	s_cbranch_execz 17                                         // 000000005940: BF880011 <print+0x3988>
	s_mov_b64 s[12:13], 0                                      // 000000005944: BE8C0180
	s_sleep 1                                                  // 000000005948: BF8E0001
	global_store_dwordx2 v[8:9], v[6:7], off                   // 00000000594C: DC748000 007F0608
	v_mov_b32_e32 v4, s2                                       // 000000005954: 7E080202
	v_mov_b32_e32 v5, s3                                       // 000000005958: 7E0A0203
	buffer_wbl2 sc0 sc1                                        // 00000000595C: E0A0C000 00000000
	s_waitcnt vmcnt(0)                                         // 000000005964: BF8C0F70
	global_atomic_cmpswap_x2 v[4:5], v12, v[4:7], s[8:9] offset:32 sc0 sc1// 000000005968: DF858020 0408040C
	s_waitcnt vmcnt(0)                                         // 000000005970: BF8C0F70
	v_cmp_eq_u64_e32 vcc, v[4:5], v[6:7]                       // 000000005974: 7DD40D04
	s_or_b64 s[12:13], vcc, s[12:13]                           // 000000005978: 878C0C6A
	v_mov_b64_e32 v[6:7], v[4:5]                               // 00000000597C: 7E0C7104
	s_andn2_b64 exec, exec, s[12:13]                           // 000000005980: 89FE0C7E
	s_cbranch_execnz 65520                                     // 000000005984: BF89FFF0 <print+0x3948>
	s_or_b64 exec, exec, s[10:11]                              // 000000005988: 87FE0A7E
	v_mov_b32_e32 v7, 0                                        // 00000000598C: 7E0E0280
	global_load_dwordx2 v[4:5], v7, s[8:9] offset:16           // 000000005990: DC548010 04080007
	s_mov_b64 s[10:11], exec                                   // 000000005998: BE8A017E
	v_mbcnt_lo_u32_b32 v6, s10, 0                              // 00000000599C: D28C0006 0001000A
	v_mbcnt_hi_u32_b32 v6, s11, v6                             // 0000000059A4: D28D0006 00020C0B
	v_cmp_eq_u32_e32 vcc, 0, v6                                // 0000000059AC: 7D940C80
	s_and_saveexec_b64 s[12:13], vcc                           // 0000000059B0: BE8C206A
	s_cbranch_execz 7                                          // 0000000059B4: BF880007 <print+0x39d4>
	s_bcnt1_i32_b64 s10, s[10:11]                              // 0000000059B8: BE8A0D0A
	v_mov_b32_e32 v6, s10                                      // 0000000059BC: 7E0C020A
	buffer_wbl2 sc0 sc1                                        // 0000000059C0: E0A0C000 00000000
	s_waitcnt vmcnt(0)                                         // 0000000059C8: BF8C0F70
	global_atomic_add_x2 v[4:5], v[6:7], off offset:8 sc1      // 0000000059CC: DF888008 007F0604
	s_or_b64 exec, exec, s[12:13]                              // 0000000059D4: 87FE0C7E
	s_waitcnt vmcnt(0)                                         // 0000000059D8: BF8C0F70
	global_load_dwordx2 v[6:7], v[4:5], off offset:16          // 0000000059DC: DC548010 067F0004
	s_waitcnt vmcnt(0)                                         // 0000000059E4: BF8C0F70
	v_cmp_eq_u64_e32 vcc, 0, v[6:7]                            // 0000000059E8: 7DD40C80
	s_cbranch_vccnz 12                                         // 0000000059EC: BF87000C <print+0x3a20>
	global_load_dword v4, v[4:5], off offset:24                // 0000000059F0: DC508018 047F0004
	v_mov_b32_e32 v5, 0                                        // 0000000059F8: 7E0A0280
	s_waitcnt vmcnt(0)                                         // 0000000059FC: BF8C0F70
	v_readfirstlane_b32 s10, v4                                // 000000005A00: 7E140504
	s_and_b32 m0, s10, 0xffffff                                // 000000005A04: 867CFF0A 00FFFFFF
	buffer_wbl2 sc0 sc1                                        // 000000005A0C: E0A0C000 00000000
	global_store_dwordx2 v[6:7], v[4:5], off sc0 sc1           // 000000005A14: DE758000 007F0406
	s_sendmsg sendmsg(MSG_INTERRUPT)                           // 000000005A1C: BF900001
	s_or_b64 exec, exec, s[4:5]                                // 000000005A20: 87FE047E
	v_lshl_add_u64 v[4:5], v[10:11], 0, v[30:31]               // 000000005A24: D2080004 0479010A
	s_branch 8                                                 // 000000005A2C: BF820008 <print+0x3a50>
	s_or_b64 exec, exec, s[4:5]                                // 000000005A30: 87FE047E
	v_readfirstlane_b32 s4, v6                                 // 000000005A34: 7E080506
	s_cmp_eq_u32 s4, 0                                         // 000000005A38: BF068004
	s_cbranch_scc1 3                                           // 000000005A3C: BF850003 <print+0x3a4c>
	s_sleep 1                                                  // 000000005A40: BF8E0001
	s_cbranch_execnz 2                                         // 000000005A44: BF890002 <print+0x3a50>
	s_branch 11                                                // 000000005A48: BF82000B <print+0x3a78>
	s_branch 10                                                // 000000005A4C: BF82000A <print+0x3a78>
	v_mov_b32_e32 v6, 1                                        // 000000005A50: 7E0C0281
	s_and_saveexec_b64 s[4:5], s[0:1]                          // 000000005A54: BE842000
	s_cbranch_execz 65525                                      // 000000005A58: BF88FFF5 <print+0x3a30>
	global_load_dword v6, v[0:1], off offset:20 sc0 sc1        // 000000005A5C: DE518014 067F0000
	s_waitcnt vmcnt(0)                                         // 000000005A64: BF8C0F70
	buffer_inv sc0 sc1                                         // 000000005A68: E0A4C000 00000000
	v_and_b32_e32 v6, 1, v6                                    // 000000005A70: 260C0C81
	s_branch 65518                                             // 000000005A74: BF82FFEE <print+0x3a30>
	global_load_dwordx2 v[0:1], v[4:5], off                    // 000000005A78: DC548000 007F0004
	s_and_saveexec_b64 s[4:5], s[0:1]                          // 000000005A80: BE842000
	s_cbranch_execz 55                                         // 000000005A84: BF880037 <print+0x3b64>
	v_mov_b32_e32 v10, 0                                       // 000000005A88: 7E140280
	global_load_dwordx2 v[4:5], v10, s[8:9] offset:40          // 000000005A8C: DC548028 0408000A
	global_load_dwordx2 v[14:15], v10, s[8:9] offset:24 sc0 sc1// 000000005A94: DE558018 0E08000A
	global_load_dwordx2 v[6:7], v10, s[8:9]                    // 000000005A9C: DC548000 0608000A
	s_waitcnt vmcnt(2)                                         // 000000005AA4: BF8C0F72
	v_readfirstlane_b32 s10, v4                                // 000000005AA8: 7E140504
	v_readfirstlane_b32 s11, v5                                // 000000005AAC: 7E160505
	s_add_u32 s12, s10, 1                                      // 000000005AB0: 800C810A
	s_addc_u32 s13, s11, 0                                     // 000000005AB4: 820D800B
	s_add_u32 s0, s12, s2                                      // 000000005AB8: 8000020C
	s_addc_u32 s1, s13, s3                                     // 000000005ABC: 8201030D
	s_cmp_eq_u64 s[0:1], 0                                     // 000000005AC0: BF128000
	s_cselect_b32 s1, s13, s1                                  // 000000005AC4: 8501010D
	s_cselect_b32 s0, s12, s0                                  // 000000005AC8: 8500000C
	s_and_b64 s[2:3], s[0:1], s[10:11]                         // 000000005ACC: 86820A00
	s_mul_i32 s3, s3, 24                                       // 000000005AD0: 92039803
	s_mul_hi_u32 s10, s2, 24                                   // 000000005AD4: 960A9802
	s_mul_i32 s2, s2, 24                                       // 000000005AD8: 92029802
	s_add_i32 s3, s10, s3                                      // 000000005ADC: 8103030A
	s_waitcnt vmcnt(0)                                         // 000000005AE0: BF8C0F70
	v_lshl_add_u64 v[8:9], v[6:7], 0, s[2:3]                   // 000000005AE4: D2080008 00090106
	v_mov_b32_e32 v12, s0                                      // 000000005AEC: 7E180200
	global_store_dwordx2 v[8:9], v[14:15], off                 // 000000005AF0: DC748000 007F0E08
	v_mov_b32_e32 v13, s1                                      // 000000005AF8: 7E1A0201
	buffer_wbl2 sc0 sc1                                        // 000000005AFC: E0A0C000 00000000
	s_waitcnt vmcnt(0)                                         // 000000005B04: BF8C0F70
	global_atomic_cmpswap_x2 v[6:7], v10, v[12:15], s[8:9] offset:24 sc0 sc1// 000000005B08: DF858018 06080C0A
	s_mov_b64 s[2:3], 0                                        // 000000005B10: BE820180
	s_waitcnt vmcnt(0)                                         // 000000005B14: BF8C0F70
	v_cmp_ne_u64_e32 vcc, v[6:7], v[14:15]                     // 000000005B18: 7DDA1D06
	s_and_b64 exec, exec, vcc                                  // 000000005B1C: 86FE6A7E
	s_cbranch_execz 16                                         // 000000005B20: BF880010 <print+0x3b64>
	s_sleep 1                                                  // 000000005B24: BF8E0001
	global_store_dwordx2 v[8:9], v[6:7], off                   // 000000005B28: DC748000 007F0608
	v_mov_b32_e32 v4, s0                                       // 000000005B30: 7E080200
	v_mov_b32_e32 v5, s1                                       // 000000005B34: 7E0A0201
	buffer_wbl2 sc0 sc1                                        // 000000005B38: E0A0C000 00000000
	s_waitcnt vmcnt(0)                                         // 000000005B40: BF8C0F70
	global_atomic_cmpswap_x2 v[4:5], v10, v[4:7], s[8:9] offset:24 sc0 sc1// 000000005B44: DF858018 0408040A
	s_waitcnt vmcnt(0)                                         // 000000005B4C: BF8C0F70
	v_cmp_eq_u64_e32 vcc, v[4:5], v[6:7]                       // 000000005B50: 7DD40D04
	s_or_b64 s[2:3], vcc, s[2:3]                               // 000000005B54: 8782026A
	v_mov_b64_e32 v[6:7], v[4:5]                               // 000000005B58: 7E0C7104
	s_andn2_b64 exec, exec, s[2:3]                             // 000000005B5C: 89FE027E
	s_cbranch_execnz 65520                                     // 000000005B60: BF89FFF0 <print+0x3b24>
	s_or_b64 exec, exec, s[4:5]                                // 000000005B64: 87FE047E
	v_readfirstlane_b32 s0, v36                                // 000000005B68: 7E000524
	v_mov_b64_e32 v[8:9], 0                                    // 000000005B6C: 7E107080
	s_nop 0                                                    // 000000005B70: BF800000
	v_cmp_eq_u32_e64 s[0:1], s0, v36                           // 000000005B74: D0CA0000 00024800
	s_and_saveexec_b64 s[2:3], s[0:1]                          // 000000005B7C: BE822000
	s_cbranch_execz 65                                         // 000000005B80: BF880041 <print+0x3c88>
	v_mov_b32_e32 v4, 0                                        // 000000005B84: 7E080280
	global_load_dwordx2 v[10:11], v4, s[8:9] offset:24 sc0 sc1 // 000000005B88: DE558018 0A080004
	s_waitcnt vmcnt(0)                                         // 000000005B90: BF8C0F70
	buffer_inv sc0 sc1                                         // 000000005B94: E0A4C000 00000000
	global_load_dwordx2 v[6:7], v4, s[8:9] offset:40           // 000000005B9C: DC548028 06080004
	global_load_dwordx2 v[8:9], v4, s[8:9]                     // 000000005BA4: DC548000 08080004
	s_waitcnt vmcnt(1)                                         // 000000005BAC: BF8C0F71
	v_and_b32_e32 v5, v6, v10                                  // 000000005BB0: 260A1506
	v_and_b32_e32 v6, v7, v11                                  // 000000005BB4: 260C1707
	v_mul_lo_u32 v6, v6, 24                                    // 000000005BB8: D2850006 00013106
	v_mul_hi_u32 v7, v5, 24                                    // 000000005BC0: D2860007 00013105
	v_add_u32_e32 v7, v7, v6                                   // 000000005BC8: 680E0D07
	v_mul_lo_u32 v6, v5, 24                                    // 000000005BCC: D2850006 00013105
	s_waitcnt vmcnt(0)                                         // 000000005BD4: BF8C0F70
	v_lshl_add_u64 v[6:7], v[8:9], 0, v[6:7]                   // 000000005BD8: D2080006 04190108
	global_load_dwordx2 v[8:9], v[6:7], off sc0 sc1            // 000000005BE0: DE558000 087F0006
	s_waitcnt vmcnt(0)                                         // 000000005BE8: BF8C0F70
	global_atomic_cmpswap_x2 v[8:9], v4, v[8:11], s[8:9] offset:24 sc0 sc1// 000000005BEC: DF858018 08080804
	s_waitcnt vmcnt(0)                                         // 000000005BF4: BF8C0F70
	buffer_inv sc0 sc1                                         // 000000005BF8: E0A4C000 00000000
	v_cmp_ne_u64_e32 vcc, v[8:9], v[10:11]                     // 000000005C00: 7DDA1508
	s_and_saveexec_b64 s[4:5], vcc                             // 000000005C04: BE84206A
	s_cbranch_execz 30                                         // 000000005C08: BF88001E <print+0x3c84>
	s_mov_b64 s[10:11], 0                                      // 000000005C0C: BE8A0180
	s_sleep 1                                                  // 000000005C10: BF8E0001
	global_load_dwordx2 v[6:7], v4, s[8:9] offset:40           // 000000005C14: DC548028 06080004
	global_load_dwordx2 v[12:13], v4, s[8:9]                   // 000000005C1C: DC548000 0C080004
	v_mov_b64_e32 v[10:11], v[8:9]                             // 000000005C24: 7E147108
	s_waitcnt vmcnt(1)                                         // 000000005C28: BF8C0F71
	v_and_b32_e32 v6, v6, v10                                  // 000000005C2C: 260C1506
	v_and_b32_e32 v5, v7, v11                                  // 000000005C30: 260A1707
	s_waitcnt vmcnt(0)                                         // 000000005C34: BF8C0F70
	v_mad_u64_u32 v[6:7], s[12:13], v6, 24, v[12:13]           // 000000005C38: D1E80C06 04313106
	v_mov_b32_e32 v8, v7                                       // 000000005C40: 7E100307
	v_mad_u64_u32 v[8:9], s[12:13], v5, 24, v[8:9]             // 000000005C44: D1E80C08 04213105
	v_mov_b32_e32 v7, v8                                       // 000000005C4C: 7E0E0308
	global_load_dwordx2 v[8:9], v[6:7], off sc0 sc1            // 000000005C50: DE558000 087F0006
	s_waitcnt vmcnt(0)                                         // 000000005C58: BF8C0F70
	global_atomic_cmpswap_x2 v[8:9], v4, v[8:11], s[8:9] offset:24 sc0 sc1// 000000005C5C: DF858018 08080804
	s_waitcnt vmcnt(0)                                         // 000000005C64: BF8C0F70
	buffer_inv sc0 sc1                                         // 000000005C68: E0A4C000 00000000
	v_cmp_eq_u64_e32 vcc, v[8:9], v[10:11]                     // 000000005C70: 7DD41508
	s_or_b64 s[10:11], vcc, s[10:11]                           // 000000005C74: 878A0A6A
	s_andn2_b64 exec, exec, s[10:11]                           // 000000005C78: 89FE0A7E
	s_cbranch_execnz 65508                                     // 000000005C7C: BF89FFE4 <print+0x3c10>
	s_or_b64 exec, exec, s[10:11]                              // 000000005C80: 87FE0A7E
	s_or_b64 exec, exec, s[4:5]                                // 000000005C84: 87FE047E
	s_or_b64 exec, exec, s[2:3]                                // 000000005C88: 87FE027E
	v_mov_b32_e32 v31, 0                                       // 000000005C8C: 7E3E0280
	global_load_dwordx2 v[10:11], v31, s[8:9] offset:40        // 000000005C90: DC548028 0A08001F
	global_load_dwordx4 v[4:7], v31, s[8:9]                    // 000000005C98: DC5C8000 0408001F
	v_readfirstlane_b32 s3, v9                                 // 000000005CA0: 7E060509
	v_readfirstlane_b32 s2, v8                                 // 000000005CA4: 7E040508
	s_mov_b64 s[4:5], exec                                     // 000000005CA8: BE84017E
	s_waitcnt vmcnt(1)                                         // 000000005CAC: BF8C0F71
	v_readfirstlane_b32 s10, v10                               // 000000005CB0: 7E14050A
	v_readfirstlane_b32 s11, v11                               // 000000005CB4: 7E16050B
	s_and_b64 s[10:11], s[10:11], s[2:3]                       // 000000005CB8: 868A020A
	s_mul_i32 s12, s11, 24                                     // 000000005CBC: 920C980B
	s_mul_hi_u32 s13, s10, 24                                  // 000000005CC0: 960D980A
	s_add_i32 s13, s13, s12                                    // 000000005CC4: 810D0C0D
	s_mul_i32 s12, s10, 24                                     // 000000005CC8: 920C980A
	s_waitcnt vmcnt(0)                                         // 000000005CCC: BF8C0F70
	v_lshl_add_u64 v[8:9], v[4:5], 0, s[12:13]                 // 000000005CD0: D2080008 00310104
	s_and_saveexec_b64 s[12:13], s[0:1]                        // 000000005CD8: BE8C2000
	s_cbranch_execz 5                                          // 000000005CDC: BF880005 <print+0x3cf4>
	v_mov_b64_e32 v[10:11], s[4:5]                             // 000000005CE0: 7E147004
	v_mov_b32_e32 v12, 2                                       // 000000005CE4: 7E180282
	v_mov_b32_e32 v13, 1                                       // 000000005CE8: 7E1A0281
	global_store_dwordx4 v[8:9], v[10:13], off offset:8        // 000000005CEC: DC7C8008 007F0A08
	s_or_b64 exec, exec, s[12:13]                              // 000000005CF4: 87FE0C7E
	s_lshl_b64 s[4:5], s[10:11], 12                            // 000000005CF8: 8E848C0A
	v_lshl_add_u64 v[6:7], v[6:7], 0, s[4:5]                   // 000000005CFC: D2080006 00110106
	s_movk_i32 s4, 0xff1f                                      // 000000005D04: B004FF1F
	s_mov_b32 s12, 0                                           // 000000005D08: BE8C0080
	v_and_or_b32 v0, v0, s4, 32                                // 000000005D0C: D2010000 02800900
	v_readfirstlane_b32 s4, v6                                 // 000000005D14: 7E080506
	v_readfirstlane_b32 s5, v7                                 // 000000005D18: 7E0A0507
	s_mov_b32 s13, s12                                         // 000000005D1C: BE8D000C
	s_mov_b32 s14, s12                                         // 000000005D20: BE8E000C
	s_mov_b32 s15, s12                                         // 000000005D24: BE8F000C
	s_nop 1                                                    // 000000005D28: BF800001
	global_store_dwordx4 v30, v[0:3], s[4:5]                   // 000000005D2C: DC7C8000 0004001E
	s_nop 1                                                    // 000000005D34: BF800001
	v_mov_b64_e32 v[0:1], s[12:13]                             // 000000005D38: 7E00700C
	v_mov_b64_e32 v[2:3], s[14:15]                             // 000000005D3C: 7E04700E
	global_store_dwordx4 v30, v[0:3], s[4:5] offset:16         // 000000005D40: DC7C8010 0004001E
	global_store_dwordx4 v30, v[0:3], s[4:5] offset:32         // 000000005D48: DC7C8020 0004001E
	global_store_dwordx4 v30, v[0:3], s[4:5] offset:48         // 000000005D50: DC7C8030 0004001E
	s_and_saveexec_b64 s[4:5], s[0:1]                          // 000000005D58: BE842000
	s_cbranch_execz 83                                         // 000000005D5C: BF880053 <print+0x3eac>
	v_mov_b32_e32 v10, 0                                       // 000000005D60: 7E140280
	global_load_dwordx2 v[14:15], v10, s[8:9] offset:32 sc0 sc1// 000000005D64: DE558020 0E08000A
	global_load_dwordx2 v[0:1], v10, s[8:9] offset:40          // 000000005D6C: DC548028 0008000A
	v_mov_b32_e32 v12, s2                                      // 000000005D74: 7E180202
	v_mov_b32_e32 v13, s3                                      // 000000005D78: 7E1A0203
	s_waitcnt vmcnt(0)                                         // 000000005D7C: BF8C0F70
	v_readfirstlane_b32 s10, v0                                // 000000005D80: 7E140500
	v_readfirstlane_b32 s11, v1                                // 000000005D84: 7E160501
	s_and_b64 s[10:11], s[10:11], s[2:3]                       // 000000005D88: 868A020A
	s_mul_i32 s11, s11, 24                                     // 000000005D8C: 920B980B
	s_mul_hi_u32 s12, s10, 24                                  // 000000005D90: 960C980A
	s_mul_i32 s10, s10, 24                                     // 000000005D94: 920A980A
	s_add_i32 s11, s12, s11                                    // 000000005D98: 810B0B0C
	v_lshl_add_u64 v[4:5], v[4:5], 0, s[10:11]                 // 000000005D9C: D2080004 00290104
	global_store_dwordx2 v[4:5], v[14:15], off                 // 000000005DA4: DC748000 007F0E04
	buffer_wbl2 sc0 sc1                                        // 000000005DAC: E0A0C000 00000000
	s_waitcnt vmcnt(0)                                         // 000000005DB4: BF8C0F70
	global_atomic_cmpswap_x2 v[2:3], v10, v[12:15], s[8:9] offset:32 sc0 sc1// 000000005DB8: DF858020 02080C0A
	s_waitcnt vmcnt(0)                                         // 000000005DC0: BF8C0F70
	v_cmp_ne_u64_e32 vcc, v[2:3], v[14:15]                     // 000000005DC4: 7DDA1D02
	s_and_saveexec_b64 s[10:11], vcc                           // 000000005DC8: BE8A206A
	s_cbranch_execz 17                                         // 000000005DCC: BF880011 <print+0x3e14>
	s_mov_b64 s[12:13], 0                                      // 000000005DD0: BE8C0180
	s_sleep 1                                                  // 000000005DD4: BF8E0001
	global_store_dwordx2 v[4:5], v[2:3], off                   // 000000005DD8: DC748000 007F0204
	v_mov_b32_e32 v0, s2                                       // 000000005DE0: 7E000202
	v_mov_b32_e32 v1, s3                                       // 000000005DE4: 7E020203
	buffer_wbl2 sc0 sc1                                        // 000000005DE8: E0A0C000 00000000
	s_waitcnt vmcnt(0)                                         // 000000005DF0: BF8C0F70
	global_atomic_cmpswap_x2 v[0:1], v10, v[0:3], s[8:9] offset:32 sc0 sc1// 000000005DF4: DF858020 0008000A
	s_waitcnt vmcnt(0)                                         // 000000005DFC: BF8C0F70
	v_cmp_eq_u64_e32 vcc, v[0:1], v[2:3]                       // 000000005E00: 7DD40500
	s_or_b64 s[12:13], vcc, s[12:13]                           // 000000005E04: 878C0C6A
	v_mov_b64_e32 v[2:3], v[0:1]                               // 000000005E08: 7E047100
	s_andn2_b64 exec, exec, s[12:13]                           // 000000005E0C: 89FE0C7E
	s_cbranch_execnz 65520                                     // 000000005E10: BF89FFF0 <print+0x3dd4>
	s_or_b64 exec, exec, s[10:11]                              // 000000005E14: 87FE0A7E
	v_mov_b32_e32 v3, 0                                        // 000000005E18: 7E060280
	global_load_dwordx2 v[0:1], v3, s[8:9] offset:16           // 000000005E1C: DC548010 00080003
	s_mov_b64 s[10:11], exec                                   // 000000005E24: BE8A017E
	v_mbcnt_lo_u32_b32 v2, s10, 0                              // 000000005E28: D28C0002 0001000A
	v_mbcnt_hi_u32_b32 v2, s11, v2                             // 000000005E30: D28D0002 0002040B
	v_cmp_eq_u32_e32 vcc, 0, v2                                // 000000005E38: 7D940480
	s_and_saveexec_b64 s[12:13], vcc                           // 000000005E3C: BE8C206A
	s_cbranch_execz 7                                          // 000000005E40: BF880007 <print+0x3e60>
	s_bcnt1_i32_b64 s10, s[10:11]                              // 000000005E44: BE8A0D0A
	v_mov_b32_e32 v2, s10                                      // 000000005E48: 7E04020A
	buffer_wbl2 sc0 sc1                                        // 000000005E4C: E0A0C000 00000000
	s_waitcnt vmcnt(0)                                         // 000000005E54: BF8C0F70
	global_atomic_add_x2 v[0:1], v[2:3], off offset:8 sc1      // 000000005E58: DF888008 007F0200
	s_or_b64 exec, exec, s[12:13]                              // 000000005E60: 87FE0C7E
	s_waitcnt vmcnt(0)                                         // 000000005E64: BF8C0F70
	global_load_dwordx2 v[2:3], v[0:1], off offset:16          // 000000005E68: DC548010 027F0000
	s_waitcnt vmcnt(0)                                         // 000000005E70: BF8C0F70
	v_cmp_eq_u64_e32 vcc, 0, v[2:3]                            // 000000005E74: 7DD40480
	s_cbranch_vccnz 12                                         // 000000005E78: BF87000C <print+0x3eac>
	global_load_dword v0, v[0:1], off offset:24                // 000000005E7C: DC508018 007F0000
	v_mov_b32_e32 v1, 0                                        // 000000005E84: 7E020280
	s_waitcnt vmcnt(0)                                         // 000000005E88: BF8C0F70
	v_readfirstlane_b32 s10, v0                                // 000000005E8C: 7E140500
	s_and_b32 m0, s10, 0xffffff                                // 000000005E90: 867CFF0A 00FFFFFF
	buffer_wbl2 sc0 sc1                                        // 000000005E98: E0A0C000 00000000
	global_store_dwordx2 v[2:3], v[0:1], off sc0 sc1           // 000000005EA0: DE758000 007F0002
	s_sendmsg sendmsg(MSG_INTERRUPT)                           // 000000005EA8: BF900001
	s_or_b64 exec, exec, s[4:5]                                // 000000005EAC: 87FE047E
	v_lshl_add_u64 v[0:1], v[6:7], 0, v[30:31]                 // 000000005EB0: D2080000 04790106
	s_branch 8                                                 // 000000005EB8: BF820008 <print+0x3edc>
	s_or_b64 exec, exec, s[4:5]                                // 000000005EBC: 87FE047E
	v_readfirstlane_b32 s4, v2                                 // 000000005EC0: 7E080502
	s_cmp_eq_u32 s4, 0                                         // 000000005EC4: BF068004
	s_cbranch_scc1 3                                           // 000000005EC8: BF850003 <print+0x3ed8>
	s_sleep 1                                                  // 000000005ECC: BF8E0001
	s_cbranch_execnz 2                                         // 000000005ED0: BF890002 <print+0x3edc>
	s_branch 11                                                // 000000005ED4: BF82000B <print+0x3f04>
	s_branch 10                                                // 000000005ED8: BF82000A <print+0x3f04>
	v_mov_b32_e32 v2, 1                                        // 000000005EDC: 7E040281
	s_and_saveexec_b64 s[4:5], s[0:1]                          // 000000005EE0: BE842000
	s_cbranch_execz 65525                                      // 000000005EE4: BF88FFF5 <print+0x3ebc>
	global_load_dword v2, v[8:9], off offset:20 sc0 sc1        // 000000005EE8: DE518014 027F0008
	s_waitcnt vmcnt(0)                                         // 000000005EF0: BF8C0F70
	buffer_inv sc0 sc1                                         // 000000005EF4: E0A4C000 00000000
	v_and_b32_e32 v2, 1, v2                                    // 000000005EFC: 26040481
	s_branch 65518                                             // 000000005F00: BF82FFEE <print+0x3ebc>
	global_load_dwordx2 v[0:1], v[0:1], off                    // 000000005F04: DC548000 007F0000
	s_and_saveexec_b64 s[4:5], s[0:1]                          // 000000005F0C: BE842000
	s_cbranch_execz 55                                         // 000000005F10: BF880037 <print+0x3ff0>
	v_mov_b32_e32 v8, 0                                        // 000000005F14: 7E100280
	global_load_dwordx2 v[2:3], v8, s[8:9] offset:40           // 000000005F18: DC548028 02080008
	global_load_dwordx2 v[12:13], v8, s[8:9] offset:24 sc0 sc1 // 000000005F20: DE558018 0C080008
	global_load_dwordx2 v[4:5], v8, s[8:9]                     // 000000005F28: DC548000 04080008
	s_waitcnt vmcnt(2)                                         // 000000005F30: BF8C0F72
	v_readfirstlane_b32 s10, v2                                // 000000005F34: 7E140502
	v_readfirstlane_b32 s11, v3                                // 000000005F38: 7E160503
	s_add_u32 s12, s10, 1                                      // 000000005F3C: 800C810A
	s_addc_u32 s13, s11, 0                                     // 000000005F40: 820D800B
	s_add_u32 s0, s12, s2                                      // 000000005F44: 8000020C
	s_addc_u32 s1, s13, s3                                     // 000000005F48: 8201030D
	s_cmp_eq_u64 s[0:1], 0                                     // 000000005F4C: BF128000
	s_cselect_b32 s1, s13, s1                                  // 000000005F50: 8501010D
	s_cselect_b32 s0, s12, s0                                  // 000000005F54: 8500000C
	s_and_b64 s[2:3], s[0:1], s[10:11]                         // 000000005F58: 86820A00
	s_mul_i32 s3, s3, 24                                       // 000000005F5C: 92039803
	s_mul_hi_u32 s10, s2, 24                                   // 000000005F60: 960A9802
	s_mul_i32 s2, s2, 24                                       // 000000005F64: 92029802
	s_add_i32 s3, s10, s3                                      // 000000005F68: 8103030A
	s_waitcnt vmcnt(0)                                         // 000000005F6C: BF8C0F70
	v_lshl_add_u64 v[6:7], v[4:5], 0, s[2:3]                   // 000000005F70: D2080006 00090104
	v_mov_b32_e32 v10, s0                                      // 000000005F78: 7E140200
	global_store_dwordx2 v[6:7], v[12:13], off                 // 000000005F7C: DC748000 007F0C06
	v_mov_b32_e32 v11, s1                                      // 000000005F84: 7E160201
	buffer_wbl2 sc0 sc1                                        // 000000005F88: E0A0C000 00000000
	s_waitcnt vmcnt(0)                                         // 000000005F90: BF8C0F70
	global_atomic_cmpswap_x2 v[4:5], v8, v[10:13], s[8:9] offset:24 sc0 sc1// 000000005F94: DF858018 04080A08
	s_mov_b64 s[2:3], 0                                        // 000000005F9C: BE820180
	s_waitcnt vmcnt(0)                                         // 000000005FA0: BF8C0F70
	v_cmp_ne_u64_e32 vcc, v[4:5], v[12:13]                     // 000000005FA4: 7DDA1904
	s_and_b64 exec, exec, vcc                                  // 000000005FA8: 86FE6A7E
	s_cbranch_execz 16                                         // 000000005FAC: BF880010 <print+0x3ff0>
	s_sleep 1                                                  // 000000005FB0: BF8E0001
	global_store_dwordx2 v[6:7], v[4:5], off                   // 000000005FB4: DC748000 007F0406
	v_mov_b32_e32 v2, s0                                       // 000000005FBC: 7E040200
	v_mov_b32_e32 v3, s1                                       // 000000005FC0: 7E060201
	buffer_wbl2 sc0 sc1                                        // 000000005FC4: E0A0C000 00000000
	s_waitcnt vmcnt(0)                                         // 000000005FCC: BF8C0F70
	global_atomic_cmpswap_x2 v[2:3], v8, v[2:5], s[8:9] offset:24 sc0 sc1// 000000005FD0: DF858018 02080208
	s_waitcnt vmcnt(0)                                         // 000000005FD8: BF8C0F70
	v_cmp_eq_u64_e32 vcc, v[2:3], v[4:5]                       // 000000005FDC: 7DD40902
	s_or_b64 s[2:3], vcc, s[2:3]                               // 000000005FE0: 8782026A
	v_mov_b64_e32 v[4:5], v[2:3]                               // 000000005FE4: 7E087102
	s_andn2_b64 exec, exec, s[2:3]                             // 000000005FE8: 89FE027E
	s_cbranch_execnz 65520                                     // 000000005FEC: BF89FFF0 <print+0x3fb0>
	s_or_b64 exec, exec, s[4:5]                                // 000000005FF0: 87FE047E
	v_readfirstlane_b32 s0, v36                                // 000000005FF4: 7E000524
	v_mov_b64_e32 v[2:3], 0                                    // 000000005FF8: 7E047080
	s_nop 0                                                    // 000000005FFC: BF800000
	v_cmp_eq_u32_e64 s[0:1], s0, v36                           // 000000006000: D0CA0000 00024800
	s_and_saveexec_b64 s[2:3], s[0:1]                          // 000000006008: BE822000
	s_cbranch_execz 65                                         // 00000000600C: BF880041 <print+0x4114>
	v_mov_b32_e32 v4, 0                                        // 000000006010: 7E080280
	global_load_dwordx2 v[8:9], v4, s[8:9] offset:24 sc0 sc1   // 000000006014: DE558018 08080004
	s_waitcnt vmcnt(0)                                         // 00000000601C: BF8C0F70
	buffer_inv sc0 sc1                                         // 000000006020: E0A4C000 00000000
	global_load_dwordx2 v[2:3], v4, s[8:9] offset:40           // 000000006028: DC548028 02080004
	global_load_dwordx2 v[6:7], v4, s[8:9]                     // 000000006030: DC548000 06080004
	s_waitcnt vmcnt(1)                                         // 000000006038: BF8C0F71
	v_and_b32_e32 v2, v2, v8                                   // 00000000603C: 26041102
	v_and_b32_e32 v3, v3, v9                                   // 000000006040: 26061303
	v_mul_lo_u32 v3, v3, 24                                    // 000000006044: D2850003 00013103
	v_mul_hi_u32 v5, v2, 24                                    // 00000000604C: D2860005 00013102
	v_add_u32_e32 v3, v5, v3                                   // 000000006054: 68060705
	v_mul_lo_u32 v2, v2, 24                                    // 000000006058: D2850002 00013102
	s_waitcnt vmcnt(0)                                         // 000000006060: BF8C0F70
	v_lshl_add_u64 v[2:3], v[6:7], 0, v[2:3]                   // 000000006064: D2080002 04090106
	global_load_dwordx2 v[6:7], v[2:3], off sc0 sc1            // 00000000606C: DE558000 067F0002
	s_waitcnt vmcnt(0)                                         // 000000006074: BF8C0F70
	global_atomic_cmpswap_x2 v[2:3], v4, v[6:9], s[8:9] offset:24 sc0 sc1// 000000006078: DF858018 02080604
	s_waitcnt vmcnt(0)                                         // 000000006080: BF8C0F70
	buffer_inv sc0 sc1                                         // 000000006084: E0A4C000 00000000
	v_cmp_ne_u64_e32 vcc, v[2:3], v[8:9]                       // 00000000608C: 7DDA1102
	s_and_saveexec_b64 s[4:5], vcc                             // 000000006090: BE84206A
	s_cbranch_execz 30                                         // 000000006094: BF88001E <print+0x4110>
	s_mov_b64 s[10:11], 0                                      // 000000006098: BE8A0180
	s_sleep 1                                                  // 00000000609C: BF8E0001
	global_load_dwordx2 v[6:7], v4, s[8:9] offset:40           // 0000000060A0: DC548028 06080004
	global_load_dwordx2 v[10:11], v4, s[8:9]                   // 0000000060A8: DC548000 0A080004
	v_mov_b64_e32 v[8:9], v[2:3]                               // 0000000060B0: 7E107102
	s_waitcnt vmcnt(1)                                         // 0000000060B4: BF8C0F71
	v_and_b32_e32 v2, v6, v8                                   // 0000000060B8: 26041106
	s_waitcnt vmcnt(0)                                         // 0000000060BC: BF8C0F70
	v_mad_u64_u32 v[2:3], s[12:13], v2, 24, v[10:11]           // 0000000060C0: D1E80C02 04293102
	v_and_b32_e32 v5, v7, v9                                   // 0000000060C8: 260A1307
	v_mov_b32_e32 v6, v3                                       // 0000000060CC: 7E0C0303
	v_mad_u64_u32 v[6:7], s[12:13], v5, 24, v[6:7]             // 0000000060D0: D1E80C06 04193105
	v_mov_b32_e32 v3, v6                                       // 0000000060D8: 7E060306
	global_load_dwordx2 v[6:7], v[2:3], off sc0 sc1            // 0000000060DC: DE558000 067F0002
	s_waitcnt vmcnt(0)                                         // 0000000060E4: BF8C0F70
	global_atomic_cmpswap_x2 v[2:3], v4, v[6:9], s[8:9] offset:24 sc0 sc1// 0000000060E8: DF858018 02080604
	s_waitcnt vmcnt(0)                                         // 0000000060F0: BF8C0F70
	buffer_inv sc0 sc1                                         // 0000000060F4: E0A4C000 00000000
	v_cmp_eq_u64_e32 vcc, v[2:3], v[8:9]                       // 0000000060FC: 7DD41102
	s_or_b64 s[10:11], vcc, s[10:11]                           // 000000006100: 878A0A6A
	s_andn2_b64 exec, exec, s[10:11]                           // 000000006104: 89FE0A7E
	s_cbranch_execnz 65508                                     // 000000006108: BF89FFE4 <print+0x409c>
	s_or_b64 exec, exec, s[10:11]                              // 00000000610C: 87FE0A7E
	s_or_b64 exec, exec, s[4:5]                                // 000000006110: 87FE047E
	s_or_b64 exec, exec, s[2:3]                                // 000000006114: 87FE027E
	v_mov_b32_e32 v10, 0                                       // 000000006118: 7E140280
	global_load_dwordx2 v[8:9], v10, s[8:9] offset:40          // 00000000611C: DC548028 0808000A
	global_load_dwordx4 v[4:7], v10, s[8:9]                    // 000000006124: DC5C8000 0408000A
	v_readfirstlane_b32 s3, v3                                 // 00000000612C: 7E060503
	v_readfirstlane_b32 s2, v2                                 // 000000006130: 7E040502
	s_mov_b64 s[4:5], exec                                     // 000000006134: BE84017E
	s_waitcnt vmcnt(1)                                         // 000000006138: BF8C0F71
	v_readfirstlane_b32 s10, v8                                // 00000000613C: 7E140508
	v_readfirstlane_b32 s11, v9                                // 000000006140: 7E160509
	s_and_b64 s[10:11], s[10:11], s[2:3]                       // 000000006144: 868A020A
	s_mul_i32 s12, s11, 24                                     // 000000006148: 920C980B
	s_mul_hi_u32 s13, s10, 24                                  // 00000000614C: 960D980A
	s_add_i32 s13, s13, s12                                    // 000000006150: 810D0C0D
	s_mul_i32 s12, s10, 24                                     // 000000006154: 920C980A
	s_waitcnt vmcnt(0)                                         // 000000006158: BF8C0F70
	v_lshl_add_u64 v[8:9], v[4:5], 0, s[12:13]                 // 00000000615C: D2080008 00310104
	s_and_saveexec_b64 s[12:13], s[0:1]                        // 000000006164: BE8C2000
	s_cbranch_execz 5                                          // 000000006168: BF880005 <print+0x4180>
	v_mov_b64_e32 v[10:11], s[4:5]                             // 00000000616C: 7E147004
	v_mov_b32_e32 v12, 2                                       // 000000006170: 7E180282
	v_mov_b32_e32 v13, 1                                       // 000000006174: 7E1A0281
	global_store_dwordx4 v[8:9], v[10:13], off offset:8        // 000000006178: DC7C8008 007F0A08
	s_or_b64 exec, exec, s[12:13]                              // 000000006180: 87FE0C7E
	s_lshl_b64 s[4:5], s[10:11], 12                            // 000000006184: 8E848C0A
	v_lshl_add_u64 v[6:7], v[6:7], 0, s[4:5]                   // 000000006188: D2080006 00110106
	s_movk_i32 s4, 0xff1d                                      // 000000006190: B004FF1D
	v_and_or_b32 v0, v0, s4, 34                                // 000000006194: D2010000 02880900
	s_mov_b32 s4, 0                                            // 00000000619C: BE840080
	v_mov_b32_e32 v2, s6                                       // 0000000061A0: 7E040206
	v_mov_b32_e32 v3, s7                                       // 0000000061A4: 7E060207
	v_readfirstlane_b32 s10, v6                                // 0000000061A8: 7E140506
	v_readfirstlane_b32 s11, v7                                // 0000000061AC: 7E160507
	s_mov_b32 s5, s4                                           // 0000000061B0: BE850004
	s_mov_b32 s6, s4                                           // 0000000061B4: BE860004
	s_mov_b32 s7, s4                                           // 0000000061B8: BE870004
	s_nop 1                                                    // 0000000061BC: BF800001
	global_store_dwordx4 v30, v[0:3], s[10:11]                 // 0000000061C0: DC7C8000 000A001E
	s_nop 1                                                    // 0000000061C8: BF800001
	v_mov_b64_e32 v[0:1], s[4:5]                               // 0000000061CC: 7E007004
	v_mov_b64_e32 v[2:3], s[6:7]                               // 0000000061D0: 7E047006
	global_store_dwordx4 v30, v[0:3], s[10:11] offset:16       // 0000000061D4: DC7C8010 000A001E
	global_store_dwordx4 v30, v[0:3], s[10:11] offset:32       // 0000000061DC: DC7C8020 000A001E
	global_store_dwordx4 v30, v[0:3], s[10:11] offset:48       // 0000000061E4: DC7C8030 000A001E
	s_and_saveexec_b64 s[4:5], s[0:1]                          // 0000000061EC: BE842000
	s_cbranch_execz 83                                         // 0000000061F0: BF880053 <print+0x4340>
	v_mov_b32_e32 v6, 0                                        // 0000000061F4: 7E0C0280
	global_load_dwordx2 v[12:13], v6, s[8:9] offset:32 sc0 sc1 // 0000000061F8: DE558020 0C080006
	global_load_dwordx2 v[0:1], v6, s[8:9] offset:40           // 000000006200: DC548028 00080006
	v_mov_b32_e32 v10, s2                                      // 000000006208: 7E140202
	v_mov_b32_e32 v11, s3                                      // 00000000620C: 7E160203
	s_waitcnt vmcnt(0)                                         // 000000006210: BF8C0F70
	v_readfirstlane_b32 s6, v0                                 // 000000006214: 7E0C0500
	v_readfirstlane_b32 s7, v1                                 // 000000006218: 7E0E0501
	s_and_b64 s[6:7], s[6:7], s[2:3]                           // 00000000621C: 86860206
	s_mul_i32 s7, s7, 24                                       // 000000006220: 92079807
	s_mul_hi_u32 s10, s6, 24                                   // 000000006224: 960A9806
	s_mul_i32 s6, s6, 24                                       // 000000006228: 92069806
	s_add_i32 s7, s10, s7                                      // 00000000622C: 8107070A
	v_lshl_add_u64 v[4:5], v[4:5], 0, s[6:7]                   // 000000006230: D2080004 00190104
	global_store_dwordx2 v[4:5], v[12:13], off                 // 000000006238: DC748000 007F0C04
	buffer_wbl2 sc0 sc1                                        // 000000006240: E0A0C000 00000000
	s_waitcnt vmcnt(0)                                         // 000000006248: BF8C0F70
	global_atomic_cmpswap_x2 v[2:3], v6, v[10:13], s[8:9] offset:32 sc0 sc1// 00000000624C: DF858020 02080A06
	s_waitcnt vmcnt(0)                                         // 000000006254: BF8C0F70
	v_cmp_ne_u64_e32 vcc, v[2:3], v[12:13]                     // 000000006258: 7DDA1902
	s_and_saveexec_b64 s[6:7], vcc                             // 00000000625C: BE86206A
	s_cbranch_execz 17                                         // 000000006260: BF880011 <print+0x42a8>
	s_mov_b64 s[10:11], 0                                      // 000000006264: BE8A0180
	s_sleep 1                                                  // 000000006268: BF8E0001
	global_store_dwordx2 v[4:5], v[2:3], off                   // 00000000626C: DC748000 007F0204
	v_mov_b32_e32 v0, s2                                       // 000000006274: 7E000202
	v_mov_b32_e32 v1, s3                                       // 000000006278: 7E020203
	buffer_wbl2 sc0 sc1                                        // 00000000627C: E0A0C000 00000000
	s_waitcnt vmcnt(0)                                         // 000000006284: BF8C0F70
	global_atomic_cmpswap_x2 v[0:1], v6, v[0:3], s[8:9] offset:32 sc0 sc1// 000000006288: DF858020 00080006
	s_waitcnt vmcnt(0)                                         // 000000006290: BF8C0F70
	v_cmp_eq_u64_e32 vcc, v[0:1], v[2:3]                       // 000000006294: 7DD40500
	s_or_b64 s[10:11], vcc, s[10:11]                           // 000000006298: 878A0A6A
	v_mov_b64_e32 v[2:3], v[0:1]                               // 00000000629C: 7E047100
	s_andn2_b64 exec, exec, s[10:11]                           // 0000000062A0: 89FE0A7E
	s_cbranch_execnz 65520                                     // 0000000062A4: BF89FFF0 <print+0x4268>
	s_or_b64 exec, exec, s[6:7]                                // 0000000062A8: 87FE067E
	v_mov_b32_e32 v3, 0                                        // 0000000062AC: 7E060280
	global_load_dwordx2 v[0:1], v3, s[8:9] offset:16           // 0000000062B0: DC548010 00080003
	s_mov_b64 s[6:7], exec                                     // 0000000062B8: BE86017E
	v_mbcnt_lo_u32_b32 v2, s6, 0                               // 0000000062BC: D28C0002 00010006
	v_mbcnt_hi_u32_b32 v2, s7, v2                              // 0000000062C4: D28D0002 00020407
	v_cmp_eq_u32_e32 vcc, 0, v2                                // 0000000062CC: 7D940480
	s_and_saveexec_b64 s[10:11], vcc                           // 0000000062D0: BE8A206A
	s_cbranch_execz 7                                          // 0000000062D4: BF880007 <print+0x42f4>
	s_bcnt1_i32_b64 s6, s[6:7]                                 // 0000000062D8: BE860D06
	v_mov_b32_e32 v2, s6                                       // 0000000062DC: 7E040206
	buffer_wbl2 sc0 sc1                                        // 0000000062E0: E0A0C000 00000000
	s_waitcnt vmcnt(0)                                         // 0000000062E8: BF8C0F70
	global_atomic_add_x2 v[0:1], v[2:3], off offset:8 sc1      // 0000000062EC: DF888008 007F0200
	s_or_b64 exec, exec, s[10:11]                              // 0000000062F4: 87FE0A7E
	s_waitcnt vmcnt(0)                                         // 0000000062F8: BF8C0F70
	global_load_dwordx2 v[2:3], v[0:1], off offset:16          // 0000000062FC: DC548010 027F0000
	s_waitcnt vmcnt(0)                                         // 000000006304: BF8C0F70
	v_cmp_eq_u64_e32 vcc, 0, v[2:3]                            // 000000006308: 7DD40480
	s_cbranch_vccnz 12                                         // 00000000630C: BF87000C <print+0x4340>
	global_load_dword v0, v[0:1], off offset:24                // 000000006310: DC508018 007F0000
	v_mov_b32_e32 v1, 0                                        // 000000006318: 7E020280
	s_waitcnt vmcnt(0)                                         // 00000000631C: BF8C0F70
	v_readfirstlane_b32 s6, v0                                 // 000000006320: 7E0C0500
	s_and_b32 m0, s6, 0xffffff                                 // 000000006324: 867CFF06 00FFFFFF
	buffer_wbl2 sc0 sc1                                        // 00000000632C: E0A0C000 00000000
	global_store_dwordx2 v[2:3], v[0:1], off sc0 sc1           // 000000006334: DE758000 007F0002
	s_sendmsg sendmsg(MSG_INTERRUPT)                           // 00000000633C: BF900001
	s_or_b64 exec, exec, s[4:5]                                // 000000006340: 87FE047E
	s_branch 8                                                 // 000000006344: BF820008 <print+0x4368>
	s_or_b64 exec, exec, s[4:5]                                // 000000006348: 87FE047E
	v_readfirstlane_b32 s4, v0                                 // 00000000634C: 7E080500
	s_cmp_eq_u32 s4, 0                                         // 000000006350: BF068004
	s_cbranch_scc1 3                                           // 000000006354: BF850003 <print+0x4364>
	s_sleep 1                                                  // 000000006358: BF8E0001
	s_cbranch_execnz 2                                         // 00000000635C: BF890002 <print+0x4368>
	s_branch 11                                                // 000000006360: BF82000B <print+0x4390>
	s_branch 10                                                // 000000006364: BF82000A <print+0x4390>
	v_mov_b32_e32 v0, 1                                        // 000000006368: 7E000281
	s_and_saveexec_b64 s[4:5], s[0:1]                          // 00000000636C: BE842000
	s_cbranch_execz 65525                                      // 000000006370: BF88FFF5 <print+0x4348>
	global_load_dword v0, v[8:9], off offset:20 sc0 sc1        // 000000006374: DE518014 007F0008
	s_waitcnt vmcnt(0)                                         // 00000000637C: BF8C0F70
	buffer_inv sc0 sc1                                         // 000000006380: E0A4C000 00000000
	v_and_b32_e32 v0, 1, v0                                    // 000000006388: 26000081
	s_branch 65518                                             // 00000000638C: BF82FFEE <print+0x4348>
	s_and_b64 exec, exec, s[0:1]                               // 000000006390: 86FE007E
	s_cbranch_execz 55                                         // 000000006394: BF880037 <print+0x4474>
	v_mov_b32_e32 v6, 0                                        // 000000006398: 7E0C0280
	global_load_dwordx2 v[0:1], v6, s[8:9] offset:40           // 00000000639C: DC548028 00080006
	global_load_dwordx2 v[10:11], v6, s[8:9] offset:24 sc0 sc1 // 0000000063A4: DE558018 0A080006
	global_load_dwordx2 v[2:3], v6, s[8:9]                     // 0000000063AC: DC548000 02080006
	s_waitcnt vmcnt(2)                                         // 0000000063B4: BF8C0F72
	v_readfirstlane_b32 s4, v0                                 // 0000000063B8: 7E080500
	v_readfirstlane_b32 s5, v1                                 // 0000000063BC: 7E0A0501
	s_add_u32 s6, s4, 1                                        // 0000000063C0: 80068104
	s_addc_u32 s7, s5, 0                                       // 0000000063C4: 82078005
	s_add_u32 s0, s6, s2                                       // 0000000063C8: 80000206
	s_addc_u32 s1, s7, s3                                      // 0000000063CC: 82010307
	s_cmp_eq_u64 s[0:1], 0                                     // 0000000063D0: BF128000
	s_cselect_b32 s1, s7, s1                                   // 0000000063D4: 85010107
	s_cselect_b32 s0, s6, s0                                   // 0000000063D8: 85000006
	s_and_b64 s[2:3], s[0:1], s[4:5]                           // 0000000063DC: 86820400
	s_mul_i32 s3, s3, 24                                       // 0000000063E0: 92039803
	s_mul_hi_u32 s4, s2, 24                                    // 0000000063E4: 96049802
	s_mul_i32 s2, s2, 24                                       // 0000000063E8: 92029802
	s_add_i32 s3, s4, s3                                       // 0000000063EC: 81030304
	s_waitcnt vmcnt(0)                                         // 0000000063F0: BF8C0F70
	v_lshl_add_u64 v[4:5], v[2:3], 0, s[2:3]                   // 0000000063F4: D2080004 00090102
	v_mov_b32_e32 v8, s0                                       // 0000000063FC: 7E100200
	global_store_dwordx2 v[4:5], v[10:11], off                 // 000000006400: DC748000 007F0A04
	v_mov_b32_e32 v9, s1                                       // 000000006408: 7E120201
	buffer_wbl2 sc0 sc1                                        // 00000000640C: E0A0C000 00000000
	s_waitcnt vmcnt(0)                                         // 000000006414: BF8C0F70
	global_atomic_cmpswap_x2 v[2:3], v6, v[8:11], s[8:9] offset:24 sc0 sc1// 000000006418: DF858018 02080806
	s_mov_b64 s[2:3], 0                                        // 000000006420: BE820180
	s_waitcnt vmcnt(0)                                         // 000000006424: BF8C0F70
	v_cmp_ne_u64_e32 vcc, v[2:3], v[10:11]                     // 000000006428: 7DDA1502
	s_and_b64 exec, exec, vcc                                  // 00000000642C: 86FE6A7E
	s_cbranch_execz 16                                         // 000000006430: BF880010 <print+0x4474>
	s_sleep 1                                                  // 000000006434: BF8E0001
	global_store_dwordx2 v[4:5], v[2:3], off                   // 000000006438: DC748000 007F0204
	v_mov_b32_e32 v0, s0                                       // 000000006440: 7E000200
	v_mov_b32_e32 v1, s1                                       // 000000006444: 7E020201
	buffer_wbl2 sc0 sc1                                        // 000000006448: E0A0C000 00000000
	s_waitcnt vmcnt(0)                                         // 000000006450: BF8C0F70
	global_atomic_cmpswap_x2 v[0:1], v6, v[0:3], s[8:9] offset:24 sc0 sc1// 000000006454: DF858018 00080006
	s_waitcnt vmcnt(0)                                         // 00000000645C: BF8C0F70
	v_cmp_eq_u64_e32 vcc, v[0:1], v[2:3]                       // 000000006460: 7DD40500
	s_or_b64 s[2:3], vcc, s[2:3]                               // 000000006464: 8782026A
	v_mov_b64_e32 v[2:3], v[0:1]                               // 000000006468: 7E047100
	s_andn2_b64 exec, exec, s[2:3]                             // 00000000646C: 89FE027E
	s_cbranch_execnz 65520                                     // 000000006470: BF89FFF0 <print+0x4434>
	s_endpgm                                                   // 000000006474: BF810000
	s_nop 0                                                    // 000000006478: BF800000
	s_nop 0                                                    // 00000000647C: BF800000
	s_nop 0                                                    // 000000006480: BF800000
	s_nop 0                                                    // 000000006484: BF800000
	s_nop 0                                                    // 000000006488: BF800000
	s_nop 0                                                    // 00000000648C: BF800000
	s_nop 0                                                    // 000000006490: BF800000
	s_nop 0                                                    // 000000006494: BF800000
	s_nop 0                                                    // 000000006498: BF800000
	s_nop 0                                                    // 00000000649C: BF800000
	s_nop 0                                                    // 0000000064A0: BF800000
	s_nop 0                                                    // 0000000064A4: BF800000
	s_nop 0                                                    // 0000000064A8: BF800000
	s_nop 0                                                    // 0000000064AC: BF800000
	s_nop 0                                                    // 0000000064B0: BF800000
	s_nop 0                                                    // 0000000064B4: BF800000
	s_nop 0                                                    // 0000000064B8: BF800000
	s_nop 0                                                    // 0000000064BC: BF800000
	s_nop 0                                                    // 0000000064C0: BF800000
	s_nop 0                                                    // 0000000064C4: BF800000
	s_nop 0                                                    // 0000000064C8: BF800000
	s_nop 0                                                    // 0000000064CC: BF800000
	s_nop 0                                                    // 0000000064D0: BF800000
	s_nop 0                                                    // 0000000064D4: BF800000
	s_nop 0                                                    // 0000000064D8: BF800000
	s_nop 0                                                    // 0000000064DC: BF800000
	s_nop 0                                                    // 0000000064E0: BF800000
	s_nop 0                                                    // 0000000064E4: BF800000
	s_nop 0                                                    // 0000000064E8: BF800000
	s_nop 0                                                    // 0000000064EC: BF800000
	s_nop 0                                                    // 0000000064F0: BF800000
	s_nop 0                                                    // 0000000064F4: BF800000
	s_nop 0                                                    // 0000000064F8: BF800000
	s_nop 0                                                    // 0000000064FC: BF800000
	s_nop 0                                                    // 000000006500: BF800000
	s_nop 0                                                    // 000000006504: BF800000
	s_nop 0                                                    // 000000006508: BF800000
	s_nop 0                                                    // 00000000650C: BF800000
	s_nop 0                                                    // 000000006510: BF800000
	s_nop 0                                                    // 000000006514: BF800000
	s_nop 0                                                    // 000000006518: BF800000
	s_nop 0                                                    // 00000000651C: BF800000
	s_nop 0                                                    // 000000006520: BF800000
	s_nop 0                                                    // 000000006524: BF800000
	s_nop 0                                                    // 000000006528: BF800000
	s_nop 0                                                    // 00000000652C: BF800000
	s_nop 0                                                    // 000000006530: BF800000
	s_nop 0                                                    // 000000006534: BF800000
	s_nop 0                                                    // 000000006538: BF800000
	s_nop 0                                                    // 00000000653C: BF800000
	s_nop 0                                                    // 000000006540: BF800000
	s_nop 0                                                    // 000000006544: BF800000
	s_nop 0                                                    // 000000006548: BF800000
	s_nop 0                                                    // 00000000654C: BF800000
	s_nop 0                                                    // 000000006550: BF800000
	s_nop 0                                                    // 000000006554: BF800000
	s_nop 0                                                    // 000000006558: BF800000
	s_nop 0                                                    // 00000000655C: BF800000
	s_nop 0                                                    // 000000006560: BF800000
	s_nop 0                                                    // 000000006564: BF800000
	s_nop 0                                                    // 000000006568: BF800000
	s_nop 0                                                    // 00000000656C: BF800000
	s_nop 0                                                    // 000000006570: BF800000
	s_nop 0                                                    // 000000006574: BF800000
	s_nop 0                                                    // 000000006578: BF800000
	s_nop 0                                                    // 00000000657C: BF800000
	s_nop 0                                                    // 000000006580: BF800000
	s_nop 0                                                    // 000000006584: BF800000
	s_nop 0                                                    // 000000006588: BF800000
	s_nop 0                                                    // 00000000658C: BF800000
	s_nop 0                                                    // 000000006590: BF800000
	s_nop 0                                                    // 000000006594: BF800000
	s_nop 0                                                    // 000000006598: BF800000
	s_nop 0                                                    // 00000000659C: BF800000
	s_nop 0                                                    // 0000000065A0: BF800000
	s_nop 0                                                    // 0000000065A4: BF800000
	s_nop 0                                                    // 0000000065A8: BF800000
	s_nop 0                                                    // 0000000065AC: BF800000
	s_nop 0                                                    // 0000000065B0: BF800000
	s_nop 0                                                    // 0000000065B4: BF800000
	s_nop 0                                                    // 0000000065B8: BF800000
	s_nop 0                                                    // 0000000065BC: BF800000
	s_nop 0                                                    // 0000000065C0: BF800000
	s_nop 0                                                    // 0000000065C4: BF800000
	s_nop 0                                                    // 0000000065C8: BF800000
	s_nop 0                                                    // 0000000065CC: BF800000
	s_nop 0                                                    // 0000000065D0: BF800000
	s_nop 0                                                    // 0000000065D4: BF800000
	s_nop 0                                                    // 0000000065D8: BF800000
	s_nop 0                                                    // 0000000065DC: BF800000
	s_nop 0                                                    // 0000000065E0: BF800000
	s_nop 0                                                    // 0000000065E4: BF800000
	s_nop 0                                                    // 0000000065E8: BF800000
	s_nop 0                                                    // 0000000065EC: BF800000
	s_nop 0                                                    // 0000000065F0: BF800000
	s_nop 0                                                    // 0000000065F4: BF800000
	s_nop 0                                                    // 0000000065F8: BF800000
	s_nop 0                                                    // 0000000065FC: BF800000
	s_nop 0                                                    // 000000006600: BF800000
	s_nop 0                                                    // 000000006604: BF800000
	s_nop 0                                                    // 000000006608: BF800000
	s_nop 0                                                    // 00000000660C: BF800000
	s_nop 0                                                    // 000000006610: BF800000
	s_nop 0                                                    // 000000006614: BF800000
	s_nop 0                                                    // 000000006618: BF800000
	s_nop 0                                                    // 00000000661C: BF800000
	s_nop 0                                                    // 000000006620: BF800000
	s_nop 0                                                    // 000000006624: BF800000
	s_nop 0                                                    // 000000006628: BF800000
	s_nop 0                                                    // 00000000662C: BF800000
	s_nop 0                                                    // 000000006630: BF800000
	s_nop 0                                                    // 000000006634: BF800000
	s_nop 0                                                    // 000000006638: BF800000
	s_nop 0                                                    // 00000000663C: BF800000
	s_nop 0                                                    // 000000006640: BF800000
	s_nop 0                                                    // 000000006644: BF800000
	s_nop 0                                                    // 000000006648: BF800000
	s_nop 0                                                    // 00000000664C: BF800000
	s_nop 0                                                    // 000000006650: BF800000
	s_nop 0                                                    // 000000006654: BF800000
	s_nop 0                                                    // 000000006658: BF800000
	s_nop 0                                                    // 00000000665C: BF800000
	s_nop 0                                                    // 000000006660: BF800000
	s_nop 0                                                    // 000000006664: BF800000
	s_nop 0                                                    // 000000006668: BF800000
	s_nop 0                                                    // 00000000666C: BF800000
	s_nop 0                                                    // 000000006670: BF800000
	s_nop 0                                                    // 000000006674: BF800000
	s_nop 0                                                    // 000000006678: BF800000
	s_nop 0                                                    // 00000000667C: BF800000
	s_nop 0                                                    // 000000006680: BF800000
	s_nop 0                                                    // 000000006684: BF800000
	s_nop 0                                                    // 000000006688: BF800000
	s_nop 0                                                    // 00000000668C: BF800000
	s_nop 0                                                    // 000000006690: BF800000
	s_nop 0                                                    // 000000006694: BF800000
	s_nop 0                                                    // 000000006698: BF800000
	s_nop 0                                                    // 00000000669C: BF800000
	s_nop 0                                                    // 0000000066A0: BF800000
	s_nop 0                                                    // 0000000066A4: BF800000
	s_nop 0                                                    // 0000000066A8: BF800000
	s_nop 0                                                    // 0000000066AC: BF800000
	s_nop 0                                                    // 0000000066B0: BF800000
	s_nop 0                                                    // 0000000066B4: BF800000
	s_nop 0                                                    // 0000000066B8: BF800000
	s_nop 0                                                    // 0000000066BC: BF800000
	s_nop 0                                                    // 0000000066C0: BF800000
	s_nop 0                                                    // 0000000066C4: BF800000
	s_nop 0                                                    // 0000000066C8: BF800000
	s_nop 0                                                    // 0000000066CC: BF800000
	s_nop 0                                                    // 0000000066D0: BF800000
	s_nop 0                                                    // 0000000066D4: BF800000
	s_nop 0                                                    // 0000000066D8: BF800000
	s_nop 0                                                    // 0000000066DC: BF800000
	s_nop 0                                                    // 0000000066E0: BF800000
	s_nop 0                                                    // 0000000066E4: BF800000
	s_nop 0                                                    // 0000000066E8: BF800000
	s_nop 0                                                    // 0000000066EC: BF800000
	s_nop 0                                                    // 0000000066F0: BF800000
	s_nop 0                                                    // 0000000066F4: BF800000
	s_nop 0                                                    // 0000000066F8: BF800000
	s_nop 0                                                    // 0000000066FC: BF800000
	s_nop 0                                                    // 000000006700: BF800000
	s_nop 0                                                    // 000000006704: BF800000
	s_nop 0                                                    // 000000006708: BF800000
	s_nop 0                                                    // 00000000670C: BF800000
	s_nop 0                                                    // 000000006710: BF800000
	s_nop 0                                                    // 000000006714: BF800000
	s_nop 0                                                    // 000000006718: BF800000
	s_nop 0                                                    // 00000000671C: BF800000
	s_nop 0                                                    // 000000006720: BF800000
	s_nop 0                                                    // 000000006724: BF800000
	s_nop 0                                                    // 000000006728: BF800000
	s_nop 0                                                    // 00000000672C: BF800000
	s_nop 0                                                    // 000000006730: BF800000
	s_nop 0                                                    // 000000006734: BF800000
	s_nop 0                                                    // 000000006738: BF800000
	s_nop 0                                                    // 00000000673C: BF800000
	s_nop 0                                                    // 000000006740: BF800000
	s_nop 0                                                    // 000000006744: BF800000
	s_nop 0                                                    // 000000006748: BF800000
	s_nop 0                                                    // 00000000674C: BF800000
	s_nop 0                                                    // 000000006750: BF800000
	s_nop 0                                                    // 000000006754: BF800000
	s_nop 0                                                    // 000000006758: BF800000
	s_nop 0                                                    // 00000000675C: BF800000
	s_nop 0                                                    // 000000006760: BF800000
	s_nop 0                                                    // 000000006764: BF800000
	s_nop 0                                                    // 000000006768: BF800000
	s_nop 0                                                    // 00000000676C: BF800000
	s_nop 0                                                    // 000000006770: BF800000
	s_nop 0                                                    // 000000006774: BF800000
	s_nop 0                                                    // 000000006778: BF800000
	s_nop 0                                                    // 00000000677C: BF800000
	s_nop 0                                                    // 000000006780: BF800000
	s_nop 0                                                    // 000000006784: BF800000
	s_nop 0                                                    // 000000006788: BF800000
	s_nop 0                                                    // 00000000678C: BF800000
	s_nop 0                                                    // 000000006790: BF800000
	s_nop 0                                                    // 000000006794: BF800000
	s_nop 0                                                    // 000000006798: BF800000
	s_nop 0                                                    // 00000000679C: BF800000
	s_nop 0                                                    // 0000000067A0: BF800000
	s_nop 0                                                    // 0000000067A4: BF800000
	s_nop 0                                                    // 0000000067A8: BF800000
	s_nop 0                                                    // 0000000067AC: BF800000
	s_nop 0                                                    // 0000000067B0: BF800000
	s_nop 0                                                    // 0000000067B4: BF800000
	s_nop 0                                                    // 0000000067B8: BF800000
	s_nop 0                                                    // 0000000067BC: BF800000
	s_nop 0                                                    // 0000000067C0: BF800000
	s_nop 0                                                    // 0000000067C4: BF800000
	s_nop 0                                                    // 0000000067C8: BF800000
	s_nop 0                                                    // 0000000067CC: BF800000
	s_nop 0                                                    // 0000000067D0: BF800000
	s_nop 0                                                    // 0000000067D4: BF800000
	s_nop 0                                                    // 0000000067D8: BF800000
	s_nop 0                                                    // 0000000067DC: BF800000
	s_nop 0                                                    // 0000000067E0: BF800000
	s_nop 0                                                    // 0000000067E4: BF800000
	s_nop 0                                                    // 0000000067E8: BF800000
	s_nop 0                                                    // 0000000067EC: BF800000
	s_nop 0                                                    // 0000000067F0: BF800000
	s_nop 0                                                    // 0000000067F4: BF800000
	s_nop 0                                                    // 0000000067F8: BF800000
	s_nop 0                                                    // 0000000067FC: BF800000
	s_nop 0                                                    // 000000006800: BF800000
	s_nop 0                                                    // 000000006804: BF800000
	s_nop 0                                                    // 000000006808: BF800000
	s_nop 0                                                    // 00000000680C: BF800000
	s_nop 0                                                    // 000000006810: BF800000
	s_nop 0                                                    // 000000006814: BF800000
	s_nop 0                                                    // 000000006818: BF800000
	s_nop 0                                                    // 00000000681C: BF800000
	s_nop 0                                                    // 000000006820: BF800000
	s_nop 0                                                    // 000000006824: BF800000
	s_nop 0                                                    // 000000006828: BF800000
	s_nop 0                                                    // 00000000682C: BF800000
	s_nop 0                                                    // 000000006830: BF800000
	s_nop 0                                                    // 000000006834: BF800000
	s_nop 0                                                    // 000000006838: BF800000
	s_nop 0                                                    // 00000000683C: BF800000
	s_nop 0                                                    // 000000006840: BF800000
	s_nop 0                                                    // 000000006844: BF800000
	s_nop 0                                                    // 000000006848: BF800000
	s_nop 0                                                    // 00000000684C: BF800000
	s_nop 0                                                    // 000000006850: BF800000
	s_nop 0                                                    // 000000006854: BF800000
	s_nop 0                                                    // 000000006858: BF800000
	s_nop 0                                                    // 00000000685C: BF800000
	s_nop 0                                                    // 000000006860: BF800000
	s_nop 0                                                    // 000000006864: BF800000
	s_nop 0                                                    // 000000006868: BF800000
	s_nop 0                                                    // 00000000686C: BF800000
	s_nop 0                                                    // 000000006870: BF800000
	s_nop 0                                                    // 000000006874: BF800000
	s_nop 0                                                    // 000000006878: BF800000
	s_nop 0                                                    // 00000000687C: BF800000
		...

0000000000006900 <__ockl_dm_alloc>:
	s_waitcnt vmcnt(0) expcnt(0) lgkmcnt(0)                    // 000000006900: BF8C0000
	s_or_saveexec_b64 s[0:1], -1                               // 000000006904: BE8021C1
	scratch_store_dword off, v40, s32                          // 000000006908: DC704000 00202800
	s_mov_b64 exec, s[0:1]                                     // 000000006910: BEFE0100
	v_writelane_b32 v40, s34, 0                                // 000000006914: D28A0028 00010022
	v_writelane_b32 v40, s35, 1                                // 00000000691C: D28A0028 00010223
	v_writelane_b32 v40, s36, 2                                // 000000006924: D28A0028 00010424
	v_writelane_b32 v40, s37, 3                                // 00000000692C: D28A0028 00010625
	v_writelane_b32 v40, s38, 4                                // 000000006934: D28A0028 00010826
	v_writelane_b32 v40, s39, 5                                // 00000000693C: D28A0028 00010A27
	v_writelane_b32 v40, s48, 6                                // 000000006944: D28A0028 00010C30
	v_writelane_b32 v40, s49, 7                                // 00000000694C: D28A0028 00010E31
	v_writelane_b32 v40, s50, 8                                // 000000006954: D28A0028 00011032
	v_writelane_b32 v40, s51, 9                                // 00000000695C: D28A0028 00011233
	v_writelane_b32 v40, s52, 10                               // 000000006964: D28A0028 00011434
	v_writelane_b32 v40, s53, 11                               // 00000000696C: D28A0028 00011635
	v_writelane_b32 v40, s54, 12                               // 000000006974: D28A0028 00011836
	v_writelane_b32 v40, s55, 13                               // 00000000697C: D28A0028 00011A37
	v_writelane_b32 v40, s64, 14                               // 000000006984: D28A0028 00011C40
	v_writelane_b32 v40, s65, 15                               // 00000000698C: D28A0028 00011E41
	v_writelane_b32 v40, s66, 16                               // 000000006994: D28A0028 00012042
	v_writelane_b32 v40, s67, 17                               // 00000000699C: D28A0028 00012243
	v_writelane_b32 v40, s68, 18                               // 0000000069A4: D28A0028 00012444
	v_writelane_b32 v40, s69, 19                               // 0000000069AC: D28A0028 00012645
	v_writelane_b32 v40, s70, 20                               // 0000000069B4: D28A0028 00012846
	v_writelane_b32 v40, s30, 21                               // 0000000069BC: D28A0028 00012A1E
	s_nop 1                                                    // 0000000069C4: BF800001
	v_writelane_b32 v40, s31, 22                               // 0000000069C8: D28A0028 00012C1F
	v_mov_b32_e32 v3, v1                                       // 0000000069D0: 7E060301
	v_mov_b32_e32 v2, v0                                       // 0000000069D4: 7E040300
	v_mov_b64_e32 v[0:1], 0                                    // 0000000069D8: 7E007080
	v_cmp_ne_u64_e32 vcc, 0, v[2:3]                            // 0000000069DC: 7DDA0480
	s_and_saveexec_b64 s[24:25], vcc                           // 0000000069E0: BE98206A
	s_cbranch_execz 4935                                       // 0000000069E4: BF881347 <__ockl_dm_alloc+0x4e04>
	s_mov_b64 s[0:1], 0xc01                                    // 0000000069E8: BE8001FF 00000C01
	v_cmp_gt_u64_e32 vcc, s[0:1], v[2:3]                       // 0000000069F0: 7DD80400
	v_mbcnt_lo_u32_b32 v4, -1, 0                               // 0000000069F4: D28C0004 000100C1
	s_and_saveexec_b64 s[0:1], vcc                             // 0000000069FC: BE80206A
	s_xor_b64 s[26:27], exec, s[0:1]                           // 000000006A00: 889A007E
	s_cbranch_execz 4590                                       // 000000006A04: BF8811EE <__ockl_dm_alloc+0x48c0>
	s_load_dwordx2 s[28:29], s[8:9], 0x60                      // 000000006A08: C0060704 00000060
	v_max_u32_e32 v0, 16, v2                                   // 000000006A10: 1E000490
	v_ffbh_u32_e32 v1, v0                                      // 000000006A14: 7E025B00
	v_xor_b32_e32 v2, 31, v1                                   // 000000006A18: 2A04029F
	v_lshlrev_b32_e64 v2, v2, 1                                // 000000006A1C: D1120002 00010302
	s_waitcnt lgkmcnt(0)                                       // 000000006A24: BF8CC07F
	s_add_u32 s40, s28, 0x2800                                 // 000000006A28: 8028FF1C 00002800
	s_addc_u32 s41, s29, 0                                     // 000000006A30: 8229801D
	s_add_u32 s42, s28, 0x1000                                 // 000000006A34: 802AFF1C 00001000
	s_addc_u32 s43, s29, 0                                     // 000000006A3C: 822B801D
	s_add_u32 s44, s28, 0x2000                                 // 000000006A40: 802CFF1C 00002000
	s_addc_u32 s45, s29, 0                                     // 000000006A48: 822D801D
	s_add_u32 s46, s28, 0x1800                                 // 000000006A4C: 802EFF1C 00001800
	v_cmp_gt_u32_e32 vcc, v0, v2                               // 000000006A54: 7D980500
	v_lshrrev_b32_e32 v6, 1, v2                                // 000000006A58: 200C0481
	s_addc_u32 s47, s29, 0                                     // 000000006A5C: 822F801D
	v_cndmask_b32_e64 v3, 0, 1, vcc                            // 000000006A60: D1000003 01A90280
	v_or_b32_e32 v2, v6, v2                                    // 000000006A68: 28040506
	v_lshlrev_b32_e32 v1, 1, v1                                // 000000006A6C: 24020281
	s_add_u32 s56, s28, 0x1a800                                // 000000006A70: 8038FF1C 0001A800
	v_sub_u32_e32 v1, v3, v1                                   // 000000006A78: 6A020303
	v_cmp_gt_u32_e32 vcc, v0, v2                               // 000000006A7C: 7D980500
	s_addc_u32 s57, s29, 0                                     // 000000006A80: 8239801D
	v_mov_b32_e32 v12, 0                                       // 000000006A84: 7E180280
	v_addc_co_u32_e32 v6, vcc, 54, v1, vcc                     // 000000006A88: 380C02B6
	s_add_u32 s58, s28, 0x1a808                                // 000000006A8C: 803AFF1C 0001A808
	v_mov_b32_e32 v7, v12                                      // 000000006A94: 7E0E030C
	s_addc_u32 s59, s29, 0                                     // 000000006A98: 823B801D
	v_lshlrev_b64 v[0:1], 7, v[6:7]                            // 000000006A9C: D28F0000 00020C87
	v_lshl_add_u64 v[30:31], s[28:29], 0, v[0:1]               // 000000006AA4: D208001E 0401001C
	s_getpc_b64 s[0:1]                                         // 000000006AAC: BE801C00
	s_add_u32 s0, s0, 0xffffa350                               // 000000006AB0: 8000FF00 FFFFA350
	s_addc_u32 s1, s1, -1                                      // 000000006AB8: 8201FF01 FFFFFFFF
	s_movk_i32 s48, 0x1800                                     // 000000006AC0: B0301800
	v_mov_b64_e32 v[34:35], s[40:41]                           // 000000006AC4: 7E447028
	v_lshl_add_u64 v[38:39], s[42:43], 0, v[0:1]               // 000000006AC8: D2080026 0401002A
	v_lshl_add_u64 v[48:49], s[44:45], 0, v[0:1]               // 000000006AD0: D2080030 0401002C
	v_lshl_add_u64 v[50:51], s[46:47], 0, v[0:1]               // 000000006AD8: D2080032 0401002E
	v_lshlrev_b64 v[0:1], v6, 1                                // 000000006AE0: D28F0000 00010306
	v_mov_b32_e32 v5, 1                                        // 000000006AE8: 7E0A0281
	v_mad_u64_u32 v[32:33], s[0:1], v6, 28, s[0:1]             // 000000006AEC: D1E80020 00013906
	v_mad_u64_u32 v[36:37], s[0:1], v6, s48, v[34:35]          // 000000006AF4: D1E80024 04886106
	v_and_b32_e32 v2, 0xbf, v0                                 // 000000006AFC: 260400FF 000000BF
	v_mov_b32_e32 v3, v12                                      // 000000006B04: 7E06030C
	v_mov_b64_e32 v[0:1], 0                                    // 000000006B08: 7E007080
	v_cmp_ne_u64_e64 s[0:1], 0, v[2:3]                         // 000000006B0C: D0ED0000 00020480
	v_cmp_ne_u32_e64 s[2:3], 2, v6                             // 000000006B14: D0CD0002 00020C82
	v_mov_b32_e32 v8, v12                                      // 000000006B1C: 7E10030C
	v_mov_b32_e32 v9, v12                                      // 000000006B20: 7E12030C
	s_mov_b32 s21, 0                                           // 000000006B24: BE950080
	s_mov_b32 s49, 0xff00ff01                                  // 000000006B28: BEB100FF FF00FF01
	s_movk_i32 s50, 0xff                                       // 000000006B30: B03200FF
	s_mov_b32 s51, 0x10100                                     // 000000006B34: BEB300FF 00010100
	s_mov_b64 s[60:61], 0x752f                                 // 000000006B3C: BEBC01FF 0000752F
	s_movk_i32 s52, 0x300                                      // 000000006B44: B0340300
	s_movk_i32 s53, 0x2ff                                      // 000000006B48: B03502FF
	v_mov_b32_e32 v52, 0x100                                   // 000000006B4C: 7E6802FF 00000100
	s_mov_b64 s[62:63], 0x7530                                 // 000000006B54: BEBE01FF 00007530
	s_mov_b64 s[72:73], 0x4e1f                                 // 000000006B5C: BEC801FF 00004E1F
	s_mov_b32 s54, 0x200000                                    // 000000006B64: BEB600FF 00200000
	s_mov_b64 s[74:75], 0x4e20                                 // 000000006B6C: BECA01FF 00004E20
	v_mbcnt_hi_u32_b32 v102, -1, v4                            // 000000006B74: D28D0066 000208C1
	v_mov_b32_e32 v4, 3                                        // 000000006B7C: 7E080283
	v_mov_b32_e32 v16, 0x1800                                  // 000000006B80: 7E2002FF 00001800
	v_mov_b32_e32 v14, v12                                     // 000000006B88: 7E1C030C
	v_mov_b32_e32 v15, v12                                     // 000000006B8C: 7E1E030C
	v_mov_b32_e32 v17, v12                                     // 000000006B90: 7E22030C
	v_mov_b32_e32 v54, 0                                       // 000000006B94: 7E6C0280
	v_mov_b32_e32 v55, v12                                     // 000000006B98: 7E6E030C
	v_mov_b32_e32 v20, 0x200000                                // 000000006B9C: 7E2802FF 00200000
	v_mov_b32_e32 v18, v12                                     // 000000006BA4: 7E24030C
	v_mov_b32_e32 v19, v12                                     // 000000006BA8: 7E26030C
	v_mov_b32_e32 v21, v12                                     // 000000006BAC: 7E2A030C
	v_mov_b32_e32 v103, v5                                     // 000000006BB0: 7ECE0305
	v_cmp_ne_u32_e32 vcc, 0, v103                              // 000000006BB4: 7D9ACE80
	v_mov_b32_e32 v103, v12                                    // 000000006BB8: 7ECE030C
	s_and_saveexec_b64 s[76:77], vcc                           // 000000006BBC: BECC206A
	s_cbranch_execz 4476                                       // 000000006BC0: BF88117C <__ockl_dm_alloc+0x48b4>
	v_readfirstlane_b32 s4, v6                                 // 000000006BC4: 7E080506
	v_mov_b32_e32 v103, 1                                      // 000000006BC8: 7ECE0281
	s_nop 0                                                    // 000000006BCC: BF800000
	v_cmp_eq_u32_e32 vcc, s4, v6                               // 000000006BD0: 7D940C04
	s_and_saveexec_b64 s[78:79], vcc                           // 000000006BD4: BECE206A
	s_cbranch_execz 4469                                       // 000000006BD8: BF881175 <__ockl_dm_alloc+0x48b0>
	v_mov_b32_e32 v103, 1                                      // 000000006BDC: 7ECE0281
	v_mov_b32_e32 v10, 1                                       // 000000006BE0: 7E140281
	v_cmp_ne_u32_e32 vcc, 0, v10                               // 000000006BE4: 7D9A1480
	s_mov_b64 s[4:5], 0                                        // 000000006BE8: BE840180
	v_mov_b32_e32 v10, 0                                       // 000000006BEC: 7E140280
	s_and_saveexec_b64 s[88:89], vcc                           // 000000006BF0: BED8206A
	s_cbranch_execz 4457                                       // 000000006BF4: BF881169 <__ockl_dm_alloc+0x489c>
	v_mbcnt_lo_u32_b32 v3, exec_lo, 0                          // 000000006BF8: D28C0003 0001007E
	v_mbcnt_hi_u32_b32 v3, exec_hi, v3                         // 000000006C00: D28D0003 0002067F
	v_mov_b32_e32 v2, 0                                        // 000000006C08: 7E040280
	v_cmp_eq_u32_e32 vcc, 0, v3                                // 000000006C0C: 7D940680
	s_and_saveexec_b64 s[4:5], vcc                             // 000000006C10: BE84206A
	s_cbranch_execz 2                                          // 000000006C14: BF880002 <__ockl_dm_alloc+0x320>
	global_load_dword v2, v[30:31], off offset:2048 sc1        // 000000006C18: DE508800 027F001E
	s_or_b64 exec, exec, s[4:5]                                // 000000006C20: 87FE047E
	s_waitcnt vmcnt(0)                                         // 000000006C24: BF8C0F70
	v_readfirstlane_b32 s55, v2                                // 000000006C28: 7E6E0502
	s_cmp_gt_u32 s55, 0x100ff                                  // 000000006C2C: BF08FF37 000100FF
	s_mov_b64 s[4:5], -1                                       // 000000006C34: BE8401C1
	s_cbranch_scc0 2205                                        // 000000006C38: BF84089D <__ockl_dm_alloc+0x25b0>
	v_mbcnt_lo_u32_b32 v2, exec_lo, 0                          // 000000006C3C: D28C0002 0001007E
	v_mbcnt_hi_u32_b32 v112, exec_hi, v2                       // 000000006C44: D28D0070 0002047F
	s_bcnt1_i32_b64 s64, exec                                  // 000000006C4C: BEC00D7E
	v_cmp_eq_u32_e64 s[4:5], 0, v112                           // 000000006C50: D0CA0004 0002E080
	s_mov_b64 s[90:91], 0                                      // 000000006C58: BEDA0180
	v_mov_b32_e32 v22, v6                                      // 000000006C5C: 7E2C0306
	v_mov_b32_e32 v23, v12                                     // 000000006C60: 7E2E030C
	v_lshlrev_b64 v[2:3], 7, v[22:23]                          // 000000006C64: D28F0002 00022C87
	v_mov_b32_e32 v10, 0                                       // 000000006C6C: 7E140280
	v_lshl_add_u64 v[2:3], s[28:29], 0, v[2:3]                 // 000000006C70: D2080002 0409001C
	s_and_saveexec_b64 s[6:7], s[4:5]                          // 000000006C78: BE862004
	s_cbranch_execz 2                                          // 000000006C7C: BF880002 <__ockl_dm_alloc+0x388>
	global_load_dword v10, v[2:3], off sc1                     // 000000006C80: DE508000 0A7F0002
	s_or_b64 exec, exec, s[6:7]                                // 000000006C88: 87FE067E
	s_getpc_b64 s[6:7]                                         // 000000006C8C: BE861C00
	s_add_u32 s6, s6, 0xffffa174                               // 000000006C90: 8006FF06 FFFFA174
	s_addc_u32 s7, s7, -1                                      // 000000006C98: 8207FF07 FFFFFFFF
	v_mad_u64_u32 v[24:25], s[6:7], v22, 28, s[6:7]            // 000000006CA0: D1E80618 00193916
	global_load_dword v13, v[24:25], off                       // 000000006CA8: DC508000 0D7F0018
	s_waitcnt vmcnt(1)                                         // 000000006CB0: BF8C0F71
	v_readfirstlane_b32 s6, v10                                // 000000006CB4: 7E0C050A
	s_mov_b32 s12, 0x10100                                     // 000000006CB8: BE8C00FF 00010100
	s_nop 0                                                    // 000000006CC0: BF800000
	v_add_u32_e32 v10, s6, v112                                // 000000006CC4: 6814E006
	v_mul_hi_u32 v11, v10, s49                                 // 000000006CC8: D286000B 0000630A
	v_mul_u32_u24_sdwa v11, v11, s12 dst_sel:DWORD dst_unused:UNUSED_PAD src0_sel:WORD_1 src1_sel:DWORD// 000000006CD0: 101618F9 8605060B
	v_sub_u32_e32 v23, v10, v11                                // 000000006CD8: 6A2E170A
	v_mad_u64_u32 v[10:11], s[6:7], v22, s48, v[34:35]         // 000000006CDC: D1E8060A 04886116
	v_cmp_lt_u32_e32 vcc, s50, v23                             // 000000006CE4: 7D922E32
	v_mov_b32_e32 v26, v23                                     // 000000006CE8: 7E340317
	v_mov_b64_e32 v[24:25], v[10:11]                           // 000000006CEC: 7E30710A
	s_and_saveexec_b64 s[6:7], vcc                             // 000000006CF0: BE86206A
	s_cbranch_execz 9                                          // 000000006CF4: BF880009 <__ockl_dm_alloc+0x41c>
	v_add_u32_e32 v24, 0xffffff00, v23                         // 000000006CF8: 68302EFF FFFFFF00
	v_lshrrev_b32_e32 v24, 8, v24                              // 000000006D00: 20303088
	v_mad_u64_u32 v[24:25], s[10:11], v24, 24, v[10:11]        // 000000006D04: D1E80A18 04293118
	global_load_dwordx2 v[24:25], v[24:25], off sc1            // 000000006D0C: DE548000 187F0018
	v_and_b32_e32 v26, 0xff, v23                               // 000000006D14: 26342EFF 000000FF
	s_or_b64 exec, exec, s[6:7]                                // 000000006D1C: 87FE067E
	s_waitcnt vmcnt(0)                                         // 000000006D20: BF8C0F70
	v_mad_u64_u32 v[24:25], s[6:7], v26, 24, v[24:25]          // 000000006D24: D1E80618 0461311A
	global_load_dword v24, v[24:25], off offset:16 sc1         // 000000006D2C: DE508010 187F0018
	s_waitcnt vmcnt(0)                                         // 000000006D34: BF8C0F70
	v_cmp_lt_u32_e32 vcc, v24, v13                             // 000000006D38: 7D921B18
	s_cbranch_vccz 6                                           // 000000006D3C: BF860006 <__ockl_dm_alloc+0x458>
	s_ff1_i32_b64 s6, vcc                                      // 000000006D40: BE86116A
	s_lshl_b32 s6, s6, 2                                       // 000000006D44: 8E068206
	v_mov_b32_e32 v24, s6                                      // 000000006D48: 7E300206
	ds_bpermute_b32 v24, v24, v23                              // 000000006D4C: D87E0000 18001718
	s_branch 1                                                 // 000000006D54: BF820001 <__ockl_dm_alloc+0x45c>
	v_mov_b32_e32 v24, -1                                      // 000000006D58: 7E3002C1
	s_waitcnt lgkmcnt(0)                                       // 000000006D5C: BF8CC07F
	v_readfirstlane_b32 s13, v24                               // 000000006D60: 7E1A0518
	s_cmp_eq_u32 s13, -1                                       // 000000006D64: BF06C10D
	s_cselect_b64 s[6:7], -1, 0                                // 000000006D68: 858680C1
	s_mov_b64 s[10:11], -1                                     // 000000006D6C: BE8A01C1
	s_and_b64 vcc, exec, s[6:7]                                // 000000006D70: 86EA067E
	s_cbranch_vccnz 16                                         // 000000006D74: BF870010 <__ockl_dm_alloc+0x4b8>
	s_cmpk_lt_u32 s13, 0x100                                   // 000000006D78: B60D0100
	v_mov_b64_e32 v[24:25], v[10:11]                           // 000000006D7C: 7E30710A
	s_cbranch_scc1 9                                           // 000000006D80: BF850009 <__ockl_dm_alloc+0x4a8>
	s_add_i32 s10, s13, 0xffffff00                             // 000000006D84: 810AFF0D FFFFFF00
	s_lshr_b32 s10, s10, 8                                     // 000000006D8C: 8F0A880A
	v_mad_u64_u32 v[24:25], s[10:11], s10, 24, v[10:11]        // 000000006D90: D1E80A18 0429300A
	global_load_dwordx2 v[24:25], v[24:25], off sc1            // 000000006D98: DE548000 187F0018
	s_and_b32 s13, s13, 0xff                                   // 000000006DA0: 860DFF0D 000000FF
	s_waitcnt vmcnt(0)                                         // 000000006DA8: BF8C0F70
	v_mad_u64_u32 v[24:25], s[10:11], s13, 24, v[24:25]        // 000000006DAC: D1E80A18 0461300D
	s_mov_b64 s[10:11], 0                                      // 000000006DB4: BE8A0180
	s_and_b64 vcc, exec, s[10:11]                              // 000000006DB8: 86EA0A7E
	s_cbranch_vccz 13                                          // 000000006DBC: BF86000D <__ockl_dm_alloc+0x4f4>
	v_add_u32_e32 v23, s64, v23                                // 000000006DC0: 682E2E40
	v_mul_hi_u32 v24, v23, s49                                 // 000000006DC4: D2860018 00006317
	v_mul_u32_u24_sdwa v24, v24, s51 dst_sel:DWORD dst_unused:UNUSED_PAD src0_sel:WORD_1 src1_sel:DWORD// 000000006DCC: 103066F9 86050618
	v_sub_u32_e32 v23, v23, v24                                // 000000006DD4: 6A2E3117
	s_and_saveexec_b64 s[10:11], s[4:5]                        // 000000006DD8: BE8A2004
	s_cbranch_execz 2                                          // 000000006DDC: BF880002 <__ockl_dm_alloc+0x4e8>
	global_store_dword v[2:3], v23, off sc1                    // 000000006DE0: DE708000 007F1702
	s_or_b64 exec, exec, s[10:11]                              // 000000006DE8: 87FE0A7E
	s_sub_i32 s12, s12, s64                                    // 000000006DEC: 818C400C
	s_branch 1                                                 // 000000006DF0: BF820001 <__ockl_dm_alloc+0x4f8>
	v_mov_b64_e32 v[64:65], v[24:25]                           // 000000006DF4: 7E807118
	s_mov_b64 s[10:11], -1                                     // 000000006DF8: BE8A01C1
	s_andn2_b64 vcc, exec, s[6:7]                              // 000000006DFC: 89EA067E
	s_mov_b64 s[6:7], -1                                       // 000000006E00: BE8601C1
	s_cbranch_vccnz 3                                          // 000000006E04: BF870003 <__ockl_dm_alloc+0x514>
	s_cmp_lt_i32 s12, 1                                        // 000000006E08: BF04810C
	s_mov_b64 s[10:11], 0                                      // 000000006E0C: BE8A0180
	s_cselect_b64 s[6:7], -1, 0                                // 000000006E10: 858680C1
	s_andn2_b64 vcc, exec, s[6:7]                              // 000000006E14: 89EA067E
	s_cbranch_vccnz 65458                                      // 000000006E18: BF87FFB2 <__ockl_dm_alloc+0x3e4>
	s_andn2_b64 vcc, exec, s[10:11]                            // 000000006E1C: 89EA0A7E
	s_mov_b64 s[6:7], 0                                        // 000000006E20: BE860180
	s_cbranch_vccz 2075                                        // 000000006E24: BF86081B <__ockl_dm_alloc+0x2594>
	v_cmp_eq_u32_e32 vcc, v22, v6                              // 000000006E28: 7D940D16
	v_cmp_gt_u32_e64 s[6:7], 14, v22                           // 000000006E2C: D0CC0006 00022C8E
	s_and_b64 s[10:11], vcc, s[6:7]                            // 000000006E34: 868A066A
	s_mov_b64 s[6:7], 0                                        // 000000006E38: BE860180
	v_mov_b64_e32 v[2:3], 0                                    // 000000006E3C: 7E047080
	s_and_saveexec_b64 s[92:93], s[10:11]                      // 000000006E40: BEDC200A
	s_cbranch_execz 2065                                       // 000000006E44: BF880811 <__ockl_dm_alloc+0x258c>
	v_and_b32_e32 v2, -2, v22                                  // 000000006E48: 26042CC2
	v_mov_b32_e32 v3, 0                                        // 000000006E4C: 7E060280
	s_and_saveexec_b64 s[6:7], s[4:5]                          // 000000006E50: BE862004
	s_cbranch_execz 7                                          // 000000006E54: BF880007 <__ockl_dm_alloc+0x574>
	v_mov_b32_e32 v3, v12                                      // 000000006E58: 7E06030C
	v_lshlrev_b64 v[10:11], 7, v[2:3]                          // 000000006E5C: D28F000A 00020487
	v_lshl_add_u64 v[10:11], s[28:29], 0, v[10:11]             // 000000006E64: D208000A 0429001C
	global_load_dword v3, v[10:11], off offset:2304 sc1        // 000000006E6C: DE508900 037F000A
	s_or_b64 exec, exec, s[6:7]                                // 000000006E74: 87FE067E
	s_waitcnt vmcnt(0)                                         // 000000006E78: BF8C0F70
	v_readfirstlane_b32 s66, v3                                // 000000006E7C: 7E840503
	v_add_u32_e32 v22, 2, v2                                   // 000000006E80: 682C0482
	s_cmp_gt_u32 s66, 0x100ff                                  // 000000006E84: BF08FF42 000100FF
	s_mov_b64 s[6:7], -1                                       // 000000006E8C: BE8601C1
	s_cbranch_scc1 2044                                        // 000000006E90: BF8507FC <__ockl_dm_alloc+0x2584>
	v_mbcnt_lo_u32_b32 v3, exec_lo, 0                          // 000000006E94: D28C0003 0001007E
	v_mbcnt_hi_u32_b32 v113, exec_hi, v3                       // 000000006E9C: D28D0071 0002067F
	v_mov_b32_e32 v3, v12                                      // 000000006EA4: 7E06030C
	s_bcnt1_i32_b64 s65, exec                                  // 000000006EA8: BEC10D7E
	v_lshlrev_b64 v[10:11], 7, v[2:3]                          // 000000006EAC: D28F000A 00020487
	v_mov_b32_e32 v23, v12                                     // 000000006EB4: 7E2E030C
	v_lshl_add_u64 v[66:67], s[28:29], 0, v[10:11]             // 000000006EB8: D2080042 0429001C
	s_getpc_b64 s[10:11]                                       // 000000006EC0: BE8A1C00
	s_add_u32 s10, s10, 0xffff9f3c                             // 000000006EC4: 800AFF0A FFFF9F3C
	s_addc_u32 s11, s11, -1                                    // 000000006ECC: 820BFF0B FFFFFFFF
	v_mov_b64_e32 v[10:11], s[40:41]                           // 000000006ED4: 7E147028
	v_mad_u64_u32 v[68:69], s[10:11], v2, 28, s[10:11]         // 000000006ED8: D1E80A44 00293902
	v_mad_u64_u32 v[70:71], s[10:11], v22, s48, v[10:11]       // 000000006EE0: D1E80A46 04286116
	v_lshlrev_b64 v[10:11], 7, v[22:23]                        // 000000006EE8: D28F000A 00022C87
	v_lshl_add_u64 v[80:81], s[42:43], 0, v[10:11]             // 000000006EF0: D2080050 0429002A
	v_lshl_add_u64 v[82:83], s[44:45], 0, v[10:11]             // 000000006EF8: D2080052 0429002C
	v_lshl_add_u64 v[84:85], s[46:47], 0, v[10:11]             // 000000006F00: D2080054 0429002E
	v_lshlrev_b64 v[10:11], v22, 1                             // 000000006F08: D28F000A 00010316
	v_and_b32_e32 v10, 20, v10                                 // 000000006F10: 26141494
	v_mov_b32_e32 v11, v12                                     // 000000006F14: 7E16030C
	v_cmp_eq_u32_e64 s[6:7], 0, v113                           // 000000006F18: D0CA0006 0002E280
	v_cmp_ne_u64_e64 s[10:11], 0, v[10:11]                     // 000000006F20: D0ED000A 00021480
	v_cmp_ne_u32_e64 s[12:13], 0, v2                           // 000000006F28: D0CD000C 00020480
	v_mov_b32_e32 v24, v12                                     // 000000006F30: 7E30030C
	v_mov_b32_e32 v25, v12                                     // 000000006F34: 7E32030C
	s_cmp_eq_u32 s66, 0                                        // 000000006F38: BF068042
	s_mov_b64 s[14:15], -1                                     // 000000006F3C: BE8E01C1
	s_cbranch_scc1 124                                         // 000000006F40: BF85007C <__ockl_dm_alloc+0x834>
	v_mov_b32_e32 v2, 0                                        // 000000006F44: 7E040280
	s_and_saveexec_b64 s[16:17], s[6:7]                        // 000000006F48: BE902006
	s_cbranch_execz 2                                          // 000000006F4C: BF880002 <__ockl_dm_alloc+0x658>
	global_load_dword v2, v[66:67], off offset:256 sc1         // 000000006F50: DE508100 027F0042
	s_or_b64 exec, exec, s[16:17]                              // 000000006F58: 87FE107E
	global_load_dword v10, v[68:69], off offset:64             // 000000006F5C: DC508040 0A7F0044
	v_cvt_f32_u32_e32 v3, s66                                  // 000000006F64: 7E060C42
	s_waitcnt vmcnt(1)                                         // 000000006F68: BF8C0F71
	v_readfirstlane_b32 s16, v2                                // 000000006F6C: 7E200502
	s_mov_b32 s20, s66                                         // 000000006F70: BE940042
	v_rcp_iflag_f32_e32 v3, v3                                 // 000000006F74: 7E064703
	v_add_u32_e32 v2, s16, v113                                // 000000006F78: 6804E210
	s_sub_i32 s16, 0, s66                                      // 000000006F7C: 81904280
	v_mul_f32_e32 v3, 0x4f7ffffe, v3                           // 000000006F80: 0A0606FF 4F7FFFFE
	v_cvt_u32_f32_e32 v3, v3                                   // 000000006F88: 7E060F03
	v_mul_lo_u32 v11, s16, v3                                  // 000000006F8C: D285000B 00020610
	v_mul_hi_u32 v11, v3, v11                                  // 000000006F94: D286000B 00021703
	v_add_u32_e32 v11, v3, v11                                 // 000000006F9C: 68161703
	v_mul_hi_u32 v3, v2, v11                                   // 000000006FA0: D2860003 00021702
	v_mul_lo_u32 v3, v3, s66                                   // 000000006FA8: D2850003 00008503
	v_sub_u32_e32 v2, v2, v3                                   // 000000006FB0: 6A040702
	v_subrev_u32_e32 v3, s66, v2                               // 000000006FB4: 6C060442
	v_cmp_le_u32_e32 vcc, s66, v2                              // 000000006FB8: 7D960442
	s_nop 1                                                    // 000000006FBC: BF800001
	v_cndmask_b32_e32 v2, v2, v3, vcc                          // 000000006FC0: 00040702
	v_subrev_u32_e32 v3, s66, v2                               // 000000006FC4: 6C060442
	v_cmp_le_u32_e32 vcc, s66, v2                              // 000000006FC8: 7D960442
	s_nop 1                                                    // 000000006FCC: BF800001
	v_cndmask_b32_e32 v13, v2, v3, vcc                         // 000000006FD0: 001A0702
	v_cmp_lt_u32_e32 vcc, s50, v13                             // 000000006FD4: 7D921A32
	v_mov_b32_e32 v26, v13                                     // 000000006FD8: 7E34030D
	v_mov_b64_e32 v[2:3], v[70:71]                             // 000000006FDC: 7E047146
	s_and_saveexec_b64 s[16:17], vcc                           // 000000006FE0: BE90206A
	s_cbranch_execz 9                                          // 000000006FE4: BF880009 <__ockl_dm_alloc+0x70c>
	v_add_u32_e32 v2, 0xffffff00, v13                          // 000000006FE8: 68041AFF FFFFFF00
	v_lshrrev_b32_e32 v2, 8, v2                                // 000000006FF0: 20040488
	v_mad_u64_u32 v[2:3], s[18:19], v2, 24, v[70:71]           // 000000006FF4: D1E81202 05193102
	global_load_dwordx2 v[2:3], v[2:3], off sc1                // 000000006FFC: DE548000 027F0002
	v_and_b32_e32 v26, 0xff, v13                               // 000000007004: 26341AFF 000000FF
	s_or_b64 exec, exec, s[16:17]                              // 00000000700C: 87FE107E
	s_waitcnt vmcnt(0)                                         // 000000007010: BF8C0F70
	v_mad_u64_u32 v[2:3], s[16:17], v26, 24, v[2:3]            // 000000007014: D1E81002 0409311A
	global_load_dword v2, v[2:3], off offset:16 sc1            // 00000000701C: DE508010 027F0002
	s_waitcnt vmcnt(0)                                         // 000000007024: BF8C0F70
	v_cmp_lt_u32_e32 vcc, v2, v10                              // 000000007028: 7D921502
	s_cbranch_vccz 6                                           // 00000000702C: BF860006 <__ockl_dm_alloc+0x748>
	s_ff1_i32_b64 s16, vcc                                     // 000000007030: BE90116A
	s_lshl_b32 s16, s16, 2                                     // 000000007034: 8E108210
	v_mov_b32_e32 v2, s16                                      // 000000007038: 7E040210
	ds_bpermute_b32 v2, v2, v13                                // 00000000703C: D87E0000 02000D02
	s_branch 1                                                 // 000000007044: BF820001 <__ockl_dm_alloc+0x74c>
	v_mov_b32_e32 v2, -1                                       // 000000007048: 7E0402C1
	s_waitcnt lgkmcnt(0)                                       // 00000000704C: BF8CC07F
	v_readfirstlane_b32 s22, v2                                // 000000007050: 7E2C0502
	s_cmp_eq_u32 s22, -1                                       // 000000007054: BF06C116
	s_cselect_b64 s[16:17], -1, 0                              // 000000007058: 859080C1
	s_mov_b64 s[18:19], -1                                     // 00000000705C: BE9201C1
	s_and_b64 vcc, exec, s[16:17]                              // 000000007060: 86EA107E
	s_cbranch_vccnz 16                                         // 000000007064: BF870010 <__ockl_dm_alloc+0x7a8>
	s_cmpk_lt_u32 s22, 0x100                                   // 000000007068: B6160100
	v_mov_b64_e32 v[2:3], v[70:71]                             // 00000000706C: 7E047146
	s_cbranch_scc1 9                                           // 000000007070: BF850009 <__ockl_dm_alloc+0x798>
	s_add_i32 s18, s22, 0xffffff00                             // 000000007074: 8112FF16 FFFFFF00
	s_lshr_b32 s18, s18, 8                                     // 00000000707C: 8F128812
	v_mad_u64_u32 v[2:3], s[18:19], s18, 24, v[70:71]          // 000000007080: D1E81202 05193012
	global_load_dwordx2 v[2:3], v[2:3], off sc1                // 000000007088: DE548000 027F0002
	s_and_b32 s22, s22, 0xff                                   // 000000007090: 8616FF16 000000FF
	s_waitcnt vmcnt(0)                                         // 000000007098: BF8C0F70
	v_mad_u64_u32 v[2:3], s[18:19], s22, 24, v[2:3]            // 00000000709C: D1E81202 04093016
	s_mov_b64 s[18:19], 0                                      // 0000000070A4: BE920180
	s_and_b64 vcc, exec, s[18:19]                              // 0000000070A8: 86EA127E
	s_cbranch_vccz 21                                          // 0000000070AC: BF860015 <__ockl_dm_alloc+0x804>
	v_add_u32_e32 v2, s65, v13                                 // 0000000070B0: 68041A41
	v_mul_hi_u32 v3, v2, v11                                   // 0000000070B4: D2860003 00021702
	v_mul_lo_u32 v3, v3, s66                                   // 0000000070BC: D2850003 00008503
	v_sub_u32_e32 v2, v2, v3                                   // 0000000070C4: 6A040702
	v_subrev_u32_e32 v3, s66, v2                               // 0000000070C8: 6C060442
	v_cmp_le_u32_e32 vcc, s66, v2                              // 0000000070CC: 7D960442
	s_nop 1                                                    // 0000000070D0: BF800001
	v_cndmask_b32_e32 v2, v2, v3, vcc                          // 0000000070D4: 00040702
	v_subrev_u32_e32 v3, s66, v2                               // 0000000070D8: 6C060442
	v_cmp_le_u32_e32 vcc, s66, v2                              // 0000000070DC: 7D960442
	s_nop 1                                                    // 0000000070E0: BF800001
	v_cndmask_b32_e32 v13, v2, v3, vcc                         // 0000000070E4: 001A0702
	s_and_saveexec_b64 s[18:19], s[6:7]                        // 0000000070E8: BE922006
	s_cbranch_execz 2                                          // 0000000070EC: BF880002 <__ockl_dm_alloc+0x7f8>
	global_store_dword v[66:67], v13, off offset:256 sc1       // 0000000070F0: DE708100 007F0D42
	s_or_b64 exec, exec, s[18:19]                              // 0000000070F8: 87FE127E
	s_sub_i32 s20, s20, s65                                    // 0000000070FC: 81944114
	s_branch 1                                                 // 000000007100: BF820001 <__ockl_dm_alloc+0x808>
	v_mov_b64_e32 v[64:65], v[2:3]                             // 000000007104: 7E807102
	s_mov_b64 s[18:19], -1                                     // 000000007108: BE9201C1
	s_andn2_b64 vcc, exec, s[16:17]                            // 00000000710C: 89EA107E
	s_mov_b64 s[16:17], -1                                     // 000000007110: BE9001C1
	s_cbranch_vccnz 3                                          // 000000007114: BF870003 <__ockl_dm_alloc+0x824>
	s_cmp_lt_i32 s20, 1                                        // 000000007118: BF048114
	s_mov_b64 s[18:19], 0                                      // 00000000711C: BE920180
	s_cselect_b64 s[16:17], -1, 0                              // 000000007120: 859080C1
	s_andn2_b64 vcc, exec, s[16:17]                            // 000000007124: 89EA107E
	s_cbranch_vccnz 65450                                      // 000000007128: BF87FFAA <__ockl_dm_alloc+0x6d4>
	s_xor_b64 s[16:17], s[18:19], -1                           // 00000000712C: 8890C112
	s_branch 1                                                 // 000000007130: BF820001 <__ockl_dm_alloc+0x838>
	s_mov_b64 s[16:17], -1                                     // 000000007134: BE9001C1
	s_and_b64 vcc, exec, s[16:17]                              // 000000007138: 86EA107E
	s_cbranch_vccz 1743                                        // 00000000713C: BF8606CF <__ockl_dm_alloc+0x237c>
	v_mbcnt_lo_u32_b32 v2, exec_lo, 0                          // 000000007140: D28C0002 0001007E
	v_mbcnt_hi_u32_b32 v2, exec_hi, v2                         // 000000007148: D28D0002 0002047F
	v_cmp_eq_u32_e64 s[14:15], 0, v2                           // 000000007150: D0CA000E 00020480
	v_mov_b32_e32 v2, 0                                        // 000000007158: 7E040280
	s_and_saveexec_b64 s[16:17], s[14:15]                      // 00000000715C: BE90200E
	s_cbranch_execz 2                                          // 000000007160: BF880002 <__ockl_dm_alloc+0x86c>
	global_load_dword v2, v[66:67], off offset:2304 sc1        // 000000007164: DE508900 027F0042
	s_or_b64 exec, exec, s[16:17]                              // 00000000716C: 87FE107E
	s_waitcnt vmcnt(0)                                         // 000000007170: BF8C0F70
	v_readfirstlane_b32 s67, v2                                // 000000007174: 7E860502
	s_cmp_eq_u32 s67, 0x10100                                  // 000000007178: BF06FF43 00010100
	s_cbranch_scc1 852                                         // 000000007180: BF850354 <__ockl_dm_alloc+0x15d4>
	v_mov_b32_e32 v2, 0                                        // 000000007184: 7E040280
	s_and_saveexec_b64 s[16:17], s[14:15]                      // 000000007188: BE90200E
	s_cbranch_execz 7                                          // 00000000718C: BF880007 <__ockl_dm_alloc+0x8ac>
	v_mov_b32_e32 v53, v12                                     // 000000007190: 7E6A030C
	global_atomic_cmpswap v2, v[80:81], v[52:53], off sc0      // 000000007194: DD058000 027F3450
	s_waitcnt vmcnt(0)                                         // 00000000719C: BF8C0F70
	v_cmp_ne_u32_e32 vcc, 0, v2                                // 0000000071A0: 7D9A0480
	s_nop 1                                                    // 0000000071A4: BF800001
	v_cndmask_b32_e32 v2, v52, v2, vcc                         // 0000000071A8: 00040534
	s_or_b64 exec, exec, s[16:17]                              // 0000000071AC: 87FE107E
	v_readfirstlane_b32 s68, v2                                // 0000000071B0: 7E880502
	s_cmp_lg_u32 s67, s68                                      // 0000000071B4: BF074443
	s_cbranch_scc1 841                                         // 0000000071B8: BF850349 <__ockl_dm_alloc+0x15e0>
	v_mbcnt_lo_u32_b32 v3, exec_lo, 0                          // 0000000071BC: D28C0003 0001007E
	v_mbcnt_hi_u32_b32 v3, exec_hi, v3                         // 0000000071C4: D28D0003 0002067F
	v_mov_b32_e32 v2, 0                                        // 0000000071CC: 7E040280
	v_cmp_eq_u32_e64 s[16:17], 0, v3                           // 0000000071D0: D0CA0010 00020680
	s_and_saveexec_b64 s[18:19], s[16:17]                      // 0000000071D8: BE922010
	s_cbranch_execz 2                                          // 0000000071DC: BF880002 <__ockl_dm_alloc+0x8e8>
	global_load_dword v2, v[80:81], off sc1                    // 0000000071E0: DE508000 027F0050
	s_or_b64 exec, exec, s[18:19]                              // 0000000071E8: 87FE127E
	s_waitcnt vmcnt(0)                                         // 0000000071EC: BF8C0F70
	v_readfirstlane_b32 s70, v2                                // 0000000071F0: 7E8C0502
	s_cmp_eq_u32 s70, 0x10100                                  // 0000000071F4: BF06FF46 00010100
	s_mov_b32 s20, 2                                           // 0000000071FC: BE940082
	s_cbranch_scc1 699                                         // 000000007200: BF8502BB <__ockl_dm_alloc+0x13f0>
	v_mov_b32_e32 v2, 1                                        // 000000007204: 7E040281
	s_and_saveexec_b64 s[18:19], s[16:17]                      // 000000007208: BE922010
	s_cbranch_execz 24                                         // 00000000720C: BF880018 <__ockl_dm_alloc+0x970>
	global_load_dwordx2 v[28:29], v[82:83], off sc1            // 000000007210: DE548000 1C7F0052
	s_memrealtime s[94:95]                                     // 000000007218: C0941780 00000000
	s_waitcnt lgkmcnt(0)                                       // 000000007220: BF8CC07F
	v_mov_b32_e32 v3, s95                                      // 000000007224: 7E06025F
	s_waitcnt vmcnt(0)                                         // 000000007228: BF8C0F70
	v_sub_co_u32_e32 v2, vcc, s94, v28                         // 00000000722C: 3404385E
	s_nop 1                                                    // 000000007230: BF800001
	v_subb_co_u32_e32 v3, vcc, v3, v29, vcc                    // 000000007234: 3A063B03
	v_cmp_lt_u64_e32 vcc, s[60:61], v[2:3]                     // 000000007238: 7DD2043C
	v_mov_b32_e32 v2, 1                                        // 00000000723C: 7E040281
	s_and_saveexec_b64 s[22:23], vcc                           // 000000007240: BE96206A
	s_cbranch_execz 9                                          // 000000007244: BF880009 <__ockl_dm_alloc+0x96c>
	v_mov_b32_e32 v26, s94                                     // 000000007248: 7E34025E
	v_mov_b32_e32 v27, s95                                     // 00000000724C: 7E36025F
	global_atomic_cmpswap_x2 v[2:3], v[82:83], v[26:29], off sc0// 000000007250: DD858000 027F1A52
	s_waitcnt vmcnt(0)                                         // 000000007258: BF8C0F70
	v_cmp_eq_u64_e32 vcc, v[2:3], v[28:29]                     // 00000000725C: 7DD43902
	s_nop 1                                                    // 000000007260: BF800001
	v_cndmask_b32_e64 v2, 1, 2, vcc                            // 000000007264: D1000002 01A90481
	s_or_b64 exec, exec, s[22:23]                              // 00000000726C: 87FE167E
	s_or_b64 exec, exec, s[18:19]                              // 000000007270: 87FE127E
	v_readfirstlane_b32 s69, v2                                // 000000007274: 7E8A0502
	s_cmp_eq_u32 s69, 1                                        // 000000007278: BF068145
	s_mov_b32 s20, 1                                           // 00000000727C: BE940081
	s_cbranch_scc1 667                                         // 000000007280: BF85029B <__ockl_dm_alloc+0x13f0>
	v_mov_b32_e32 v3, 0                                        // 000000007284: 7E060280
	v_mov_b32_e32 v2, v3                                       // 000000007288: 7E040303
	s_and_saveexec_b64 s[94:95], s[16:17]                      // 00000000728C: BEDE2010
	s_cbranch_execz 288                                        // 000000007290: BF880120 <__ockl_dm_alloc+0xe14>
	s_load_dwordx2 s[30:31], s[8:9], 0x50                      // 000000007294: C0060784 00000050
	v_readfirstlane_b32 s18, v102                              // 00000000729C: 7E240566
	v_mov_b64_e32 v[2:3], 0                                    // 0000000072A0: 7E047080
	s_nop 0                                                    // 0000000072A4: BF800000
	v_cmp_eq_u32_e64 s[18:19], s18, v102                       // 0000000072A8: D0CA0012 0002CC12
	s_and_saveexec_b64 s[22:23], s[18:19]                      // 0000000072B0: BE962012
	s_cbranch_execz 65                                         // 0000000072B4: BF880041 <__ockl_dm_alloc+0xabc>
	s_waitcnt lgkmcnt(0)                                       // 0000000072B8: BF8CC07F
	global_load_dwordx2 v[28:29], v12, s[30:31] offset:24 sc0 sc1// 0000000072BC: DE558018 1C1E000C
	s_waitcnt vmcnt(0)                                         // 0000000072C4: BF8C0F70
	buffer_inv sc0 sc1                                         // 0000000072C8: E0A4C000 00000000
	global_load_dwordx2 v[2:3], v12, s[30:31] offset:40        // 0000000072D0: DC548028 021E000C
	global_load_dwordx2 v[10:11], v12, s[30:31]                // 0000000072D8: DC548000 0A1E000C
	s_waitcnt vmcnt(1)                                         // 0000000072E0: BF8C0F71
	v_and_b32_e32 v2, v2, v28                                  // 0000000072E4: 26043902
	v_and_b32_e32 v3, v3, v29                                  // 0000000072E8: 26063B03
	v_mul_lo_u32 v3, v3, 24                                    // 0000000072EC: D2850003 00013103
	v_mul_hi_u32 v13, v2, 24                                   // 0000000072F4: D286000D 00013102
	v_add_u32_e32 v3, v13, v3                                  // 0000000072FC: 6806070D
	v_mul_lo_u32 v2, v2, 24                                    // 000000007300: D2850002 00013102
	s_waitcnt vmcnt(0)                                         // 000000007308: BF8C0F70
	v_lshl_add_u64 v[2:3], v[10:11], 0, v[2:3]                 // 00000000730C: D2080002 0409010A
	global_load_dwordx2 v[26:27], v[2:3], off sc0 sc1          // 000000007314: DE558000 1A7F0002
	s_waitcnt vmcnt(0)                                         // 00000000731C: BF8C0F70
	global_atomic_cmpswap_x2 v[2:3], v12, v[26:29], s[30:31] offset:24 sc0 sc1// 000000007320: DF858018 021E1A0C
	s_waitcnt vmcnt(0)                                         // 000000007328: BF8C0F70
	buffer_inv sc0 sc1                                         // 00000000732C: E0A4C000 00000000
	v_cmp_ne_u64_e32 vcc, v[2:3], v[28:29]                     // 000000007334: 7DDA3902
	s_and_saveexec_b64 s[34:35], vcc                           // 000000007338: BEA2206A
	s_cbranch_execz 30                                         // 00000000733C: BF88001E <__ockl_dm_alloc+0xab8>
	s_mov_b64 s[36:37], 0                                      // 000000007340: BEA40180
	s_sleep 1                                                  // 000000007344: BF8E0001
	global_load_dwordx2 v[10:11], v12, s[30:31] offset:40      // 000000007348: DC548028 0A1E000C
	global_load_dwordx2 v[26:27], v12, s[30:31]                // 000000007350: DC548000 1A1E000C
	v_mov_b64_e32 v[28:29], v[2:3]                             // 000000007358: 7E387102
	s_waitcnt vmcnt(1)                                         // 00000000735C: BF8C0F71
	v_and_b32_e32 v2, v10, v28                                 // 000000007360: 2604390A
	s_waitcnt vmcnt(0)                                         // 000000007364: BF8C0F70
	v_mad_u64_u32 v[2:3], vcc, v2, 24, v[26:27]                // 000000007368: D1E86A02 04693102
	v_and_b32_e32 v11, v11, v29                                // 000000007370: 26163B0B
	v_mov_b32_e32 v10, v3                                      // 000000007374: 7E140303
	v_mad_u64_u32 v[10:11], vcc, v11, 24, v[10:11]             // 000000007378: D1E86A0A 0429310B
	v_mov_b32_e32 v3, v10                                      // 000000007380: 7E06030A
	global_load_dwordx2 v[26:27], v[2:3], off sc0 sc1          // 000000007384: DE558000 1A7F0002
	s_waitcnt vmcnt(0)                                         // 00000000738C: BF8C0F70
	global_atomic_cmpswap_x2 v[2:3], v12, v[26:29], s[30:31] offset:24 sc0 sc1// 000000007390: DF858018 021E1A0C
	s_waitcnt vmcnt(0)                                         // 000000007398: BF8C0F70
	buffer_inv sc0 sc1                                         // 00000000739C: E0A4C000 00000000
	v_cmp_eq_u64_e32 vcc, v[2:3], v[28:29]                     // 0000000073A4: 7DD43902
	s_or_b64 s[36:37], vcc, s[36:37]                           // 0000000073A8: 87A4246A
	s_andn2_b64 exec, exec, s[36:37]                           // 0000000073AC: 89FE247E
	s_cbranch_execnz 65508                                     // 0000000073B0: BF89FFE4 <__ockl_dm_alloc+0xa44>
	s_or_b64 exec, exec, s[36:37]                              // 0000000073B4: 87FE247E
	s_or_b64 exec, exec, s[34:35]                              // 0000000073B8: 87FE227E
	s_or_b64 exec, exec, s[22:23]                              // 0000000073BC: 87FE167E
	s_waitcnt lgkmcnt(0)                                       // 0000000073C0: BF8CC07F
	global_load_dwordx2 v[10:11], v12, s[30:31] offset:40      // 0000000073C4: DC548028 0A1E000C
	global_load_dwordx4 v[26:29], v12, s[30:31]                // 0000000073CC: DC5C8000 1A1E000C
	v_readfirstlane_b32 s35, v3                                // 0000000073D4: 7E460503
	v_readfirstlane_b32 s34, v2                                // 0000000073D8: 7E440502
	s_mov_b64 s[22:23], exec                                   // 0000000073DC: BE96017E
	s_waitcnt vmcnt(1)                                         // 0000000073E0: BF8C0F71
	v_readfirstlane_b32 vcc_lo, v10                            // 0000000073E4: 7ED4050A
	v_readfirstlane_b32 vcc_hi, v11                            // 0000000073E8: 7ED6050B
	s_and_b64 vcc, vcc, s[34:35]                               // 0000000073EC: 86EA226A
	s_mul_i32 s20, vcc_hi, 24                                  // 0000000073F0: 9214986B
	s_mul_hi_u32 s36, vcc_lo, 24                               // 0000000073F4: 9624986A
	s_add_i32 s37, s36, s20                                    // 0000000073F8: 81251424
	s_mul_i32 s36, vcc_lo, 24                                  // 0000000073FC: 9224986A
	s_waitcnt vmcnt(0)                                         // 000000007400: BF8C0F70
	v_lshl_add_u64 v[10:11], v[26:27], 0, s[36:37]             // 000000007404: D208000A 0091011A
	s_and_saveexec_b64 s[36:37], s[18:19]                      // 00000000740C: BEA42012
	s_cbranch_execz 3                                          // 000000007410: BF880003 <__ockl_dm_alloc+0xb20>
	v_mov_b64_e32 v[2:3], s[22:23]                             // 000000007414: 7E047016
	global_store_dwordx4 v[10:11], v[2:5], off offset:8        // 000000007418: DC7C8008 007F020A
	s_or_b64 exec, exec, s[36:37]                              // 000000007420: 87FE247E
	s_lshl_b64 s[22:23], vcc, 12                               // 000000007424: 8E968C6A
	v_lshl_add_u64 v[2:3], v[28:29], 0, s[22:23]               // 000000007428: D2080002 0059011C
	s_mov_b32 s22, s21                                         // 000000007430: BE960015
	s_mov_b32 s23, s21                                         // 000000007434: BE970015
	s_mov_b32 s20, s21                                         // 000000007438: BE940015
	v_mov_b64_e32 v[100:101], s[22:23]                         // 00000000743C: 7EC87016
	v_lshlrev_b32_e32 v96, 6, v102                             // 000000007440: 24C0CC86
	v_readfirstlane_b32 s36, v2                                // 000000007444: 7E480502
	v_readfirstlane_b32 s37, v3                                // 000000007448: 7E4A0503
	v_mov_b64_e32 v[98:99], s[20:21]                           // 00000000744C: 7EC47014
	s_nop 3                                                    // 000000007450: BF800003
	global_store_dwordx4 v96, v[14:17], s[36:37]               // 000000007454: DC7C8000 00240E60
	global_store_dwordx4 v96, v[98:101], s[36:37] offset:16    // 00000000745C: DC7C8010 00246260
	global_store_dwordx4 v96, v[98:101], s[36:37] offset:32    // 000000007464: DC7C8020 00246260
	global_store_dwordx4 v96, v[98:101], s[36:37] offset:48    // 00000000746C: DC7C8030 00246260
	s_and_saveexec_b64 s[22:23], s[18:19]                      // 000000007474: BE962012
	s_cbranch_execz 84                                         // 000000007478: BF880054 <__ockl_dm_alloc+0xccc>
	global_load_dwordx2 v[116:117], v12, s[30:31] offset:32 sc0 sc1// 00000000747C: DE558020 741E000C
	global_load_dwordx2 v[28:29], v12, s[30:31] offset:40      // 000000007484: DC548028 1C1E000C
	v_mov_b32_e32 v114, s34                                    // 00000000748C: 7EE40222
	v_mov_b32_e32 v115, s35                                    // 000000007490: 7EE60223
	s_waitcnt vmcnt(0)                                         // 000000007494: BF8C0F70
	v_and_b32_e32 v13, s34, v28                                // 000000007498: 261A3822
	v_and_b32_e32 v28, s35, v29                                // 00000000749C: 26383A23
	v_mul_lo_u32 v29, v28, 24                                  // 0000000074A0: D285001D 0001311C
	v_mul_hi_u32 v53, v13, 24                                  // 0000000074A8: D2860035 0001310D
	v_mul_lo_u32 v28, v13, 24                                  // 0000000074B0: D285001C 0001310D
	v_add_u32_e32 v29, v53, v29                                // 0000000074B8: 683A3B35
	v_lshl_add_u64 v[98:99], v[26:27], 0, v[28:29]             // 0000000074BC: D2080062 0471011A
	global_store_dwordx2 v[98:99], v[116:117], off             // 0000000074C4: DC748000 007F7462
	buffer_wbl2 sc0 sc1                                        // 0000000074CC: E0A0C000 00000000
	s_waitcnt vmcnt(0)                                         // 0000000074D4: BF8C0F70
	global_atomic_cmpswap_x2 v[28:29], v12, v[114:117], s[30:31] offset:32 sc0 sc1// 0000000074D8: DF858020 1C1E720C
	s_waitcnt vmcnt(0)                                         // 0000000074E0: BF8C0F70
	v_cmp_ne_u64_e32 vcc, v[28:29], v[116:117]                 // 0000000074E4: 7DDAE91C
	s_and_saveexec_b64 s[36:37], vcc                           // 0000000074E8: BEA4206A
	s_cbranch_execz 17                                         // 0000000074EC: BF880011 <__ockl_dm_alloc+0xc34>
	s_mov_b64 s[38:39], 0                                      // 0000000074F0: BEA60180
	s_sleep 1                                                  // 0000000074F4: BF8E0001
	global_store_dwordx2 v[98:99], v[28:29], off               // 0000000074F8: DC748000 007F1C62
	v_mov_b32_e32 v26, s34                                     // 000000007500: 7E340222
	v_mov_b32_e32 v27, s35                                     // 000000007504: 7E360223
	buffer_wbl2 sc0 sc1                                        // 000000007508: E0A0C000 00000000
	s_waitcnt vmcnt(0)                                         // 000000007510: BF8C0F70
	global_atomic_cmpswap_x2 v[26:27], v12, v[26:29], s[30:31] offset:32 sc0 sc1// 000000007514: DF858020 1A1E1A0C
	s_waitcnt vmcnt(0)                                         // 00000000751C: BF8C0F70
	v_cmp_eq_u64_e32 vcc, v[26:27], v[28:29]                   // 000000007520: 7DD4391A
	s_or_b64 s[38:39], vcc, s[38:39]                           // 000000007524: 87A6266A
	v_mov_b64_e32 v[28:29], v[26:27]                           // 000000007528: 7E38711A
	s_andn2_b64 exec, exec, s[38:39]                           // 00000000752C: 89FE267E
	s_cbranch_execnz 65520                                     // 000000007530: BF89FFF0 <__ockl_dm_alloc+0xbf4>
	s_or_b64 exec, exec, s[36:37]                              // 000000007534: 87FE247E
	global_load_dwordx2 v[26:27], v12, s[30:31] offset:16      // 000000007538: DC548010 1A1E000C
	s_mov_b64 s[38:39], exec                                   // 000000007540: BEA6017E
	v_mbcnt_lo_u32_b32 v13, s38, 0                             // 000000007544: D28C000D 00010026
	v_mbcnt_hi_u32_b32 v13, s39, v13                           // 00000000754C: D28D000D 00021A27
	v_cmp_eq_u32_e32 vcc, 0, v13                               // 000000007554: 7D941A80
	s_and_saveexec_b64 s[36:37], vcc                           // 000000007558: BEA4206A
	s_cbranch_execz 8                                          // 00000000755C: BF880008 <__ockl_dm_alloc+0xc80>
	s_bcnt1_i32_b64 s20, s[38:39]                              // 000000007560: BE940D26
	v_mov_b32_e32 v28, s20                                     // 000000007564: 7E380214
	v_mov_b32_e32 v29, v12                                     // 000000007568: 7E3A030C
	buffer_wbl2 sc0 sc1                                        // 00000000756C: E0A0C000 00000000
	s_waitcnt vmcnt(0)                                         // 000000007574: BF8C0F70
	global_atomic_add_x2 v[26:27], v[28:29], off offset:8 sc1  // 000000007578: DF888008 007F1C1A
	s_or_b64 exec, exec, s[36:37]                              // 000000007580: 87FE247E
	s_waitcnt vmcnt(0)                                         // 000000007584: BF8C0F70
	global_load_dwordx2 v[28:29], v[26:27], off offset:16      // 000000007588: DC548010 1C7F001A
	s_waitcnt vmcnt(0)                                         // 000000007590: BF8C0F70
	v_cmp_eq_u64_e32 vcc, 0, v[28:29]                          // 000000007594: 7DD43880
	s_cbranch_vccnz 12                                         // 000000007598: BF87000C <__ockl_dm_alloc+0xccc>
	global_load_dword v26, v[26:27], off offset:24             // 00000000759C: DC508018 1A7F001A
	v_mov_b32_e32 v27, v12                                     // 0000000075A4: 7E36030C
	s_waitcnt vmcnt(0)                                         // 0000000075A8: BF8C0F70
	v_readfirstlane_b32 s20, v26                               // 0000000075AC: 7E28051A
	s_and_b32 m0, s20, 0xffffff                                // 0000000075B0: 867CFF14 00FFFFFF
	buffer_wbl2 sc0 sc1                                        // 0000000075B8: E0A0C000 00000000
	global_store_dwordx2 v[28:29], v[26:27], off sc0 sc1       // 0000000075C0: DE758000 007F1A1C
	s_sendmsg sendmsg(MSG_INTERRUPT)                           // 0000000075C8: BF900001
	s_or_b64 exec, exec, s[22:23]                              // 0000000075CC: 87FE167E
	v_mov_b32_e32 v97, v12                                     // 0000000075D0: 7EC2030C
	v_lshl_add_u64 v[2:3], v[2:3], 0, v[96:97]                 // 0000000075D4: D2080002 05810102
	v_mov_b32_e32 v13, 1                                       // 0000000075DC: 7E1A0281
	s_and_saveexec_b64 s[22:23], s[18:19]                      // 0000000075E0: BE962012
	s_cbranch_execz 6                                          // 0000000075E4: BF880006 <__ockl_dm_alloc+0xd00>
	global_load_dword v13, v[10:11], off offset:20 sc0 sc1     // 0000000075E8: DE518014 0D7F000A
	s_waitcnt vmcnt(0)                                         // 0000000075F0: BF8C0F70
	buffer_inv sc0 sc1                                         // 0000000075F4: E0A4C000 00000000
	v_and_b32_e32 v13, 1, v13                                  // 0000000075FC: 261A1A81
	s_or_b64 exec, exec, s[22:23]                              // 000000007600: 87FE167E
	v_readfirstlane_b32 s20, v13                               // 000000007604: 7E28050D
	s_cmp_eq_u32 s20, 0                                        // 000000007608: BF068014
	s_cbranch_scc1 3                                           // 00000000760C: BF850003 <__ockl_dm_alloc+0xd1c>
	s_mov_b64 s[22:23], 0                                      // 000000007610: BE960180
	s_sleep 1                                                  // 000000007614: BF8E0001
	s_branch 1                                                 // 000000007618: BF820001 <__ockl_dm_alloc+0xd20>
	s_mov_b64 s[22:23], -1                                     // 00000000761C: BE9601C1
	s_andn2_b64 vcc, exec, s[22:23]                            // 000000007620: 89EA167E
	s_cbranch_vccnz 65517                                      // 000000007624: BF87FFED <__ockl_dm_alloc+0xcdc>
	global_load_dwordx2 v[2:3], v[2:3], off                    // 000000007628: DC548000 027F0002
	s_and_saveexec_b64 s[22:23], s[18:19]                      // 000000007630: BE962012
	s_cbranch_execz 54                                         // 000000007634: BF880036 <__ockl_dm_alloc+0xe10>
	global_load_dwordx2 v[10:11], v12, s[30:31] offset:40      // 000000007638: DC548028 0A1E000C
	global_load_dwordx2 v[98:99], v12, s[30:31] offset:24 sc0 sc1// 000000007640: DE558018 621E000C
	global_load_dwordx2 v[26:27], v12, s[30:31]                // 000000007648: DC548000 1A1E000C
	s_waitcnt vmcnt(2)                                         // 000000007650: BF8C0F72
	v_readfirstlane_b32 vcc_lo, v10                            // 000000007654: 7ED4050A
	v_readfirstlane_b32 vcc_hi, v11                            // 000000007658: 7ED6050B
	s_add_u32 s20, vcc_lo, 1                                   // 00000000765C: 8014816A
	s_addc_u32 s36, vcc_hi, 0                                  // 000000007660: 8224806B
	s_add_u32 s18, s20, s34                                    // 000000007664: 80122214
	s_addc_u32 s19, s36, s35                                   // 000000007668: 82132324
	s_cmp_eq_u64 s[18:19], 0                                   // 00000000766C: BF128012
	s_cselect_b32 s19, s36, s19                                // 000000007670: 85131324
	s_cselect_b32 s18, s20, s18                                // 000000007674: 85121214
	s_and_b64 vcc, s[18:19], vcc                               // 000000007678: 86EA6A12
	s_mul_i32 s20, vcc_hi, 24                                  // 00000000767C: 9214986B
	s_mul_hi_u32 vcc_hi, vcc_lo, 24                            // 000000007680: 966B986A
	s_mul_i32 vcc_lo, vcc_lo, 24                               // 000000007684: 926A986A
	s_add_i32 vcc_hi, vcc_hi, s20                              // 000000007688: 816B146B
	s_waitcnt vmcnt(0)                                         // 00000000768C: BF8C0F70
	v_lshl_add_u64 v[10:11], v[26:27], 0, vcc                  // 000000007690: D208000A 01A9011A
	v_mov_b32_e32 v96, s18                                     // 000000007698: 7EC00212
	global_store_dwordx2 v[10:11], v[98:99], off               // 00000000769C: DC748000 007F620A
	v_mov_b32_e32 v97, s19                                     // 0000000076A4: 7EC20213
	buffer_wbl2 sc0 sc1                                        // 0000000076A8: E0A0C000 00000000
	s_waitcnt vmcnt(0)                                         // 0000000076B0: BF8C0F70
	global_atomic_cmpswap_x2 v[28:29], v12, v[96:99], s[30:31] offset:24 sc0 sc1// 0000000076B4: DF858018 1C1E600C
	s_waitcnt vmcnt(0)                                         // 0000000076BC: BF8C0F70
	v_cmp_ne_u64_e32 vcc, v[28:29], v[98:99]                   // 0000000076C0: 7DDAC51C
	s_and_b64 exec, exec, vcc                                  // 0000000076C4: 86FE6A7E
	s_cbranch_execz 17                                         // 0000000076C8: BF880011 <__ockl_dm_alloc+0xe10>
	s_mov_b64 s[34:35], 0                                      // 0000000076CC: BEA20180
	s_sleep 1                                                  // 0000000076D0: BF8E0001
	global_store_dwordx2 v[10:11], v[28:29], off               // 0000000076D4: DC748000 007F1C0A
	v_mov_b32_e32 v26, s18                                     // 0000000076DC: 7E340212
	v_mov_b32_e32 v27, s19                                     // 0000000076E0: 7E360213
	buffer_wbl2 sc0 sc1                                        // 0000000076E4: E0A0C000 00000000
	s_waitcnt vmcnt(0)                                         // 0000000076EC: BF8C0F70
	global_atomic_cmpswap_x2 v[26:27], v12, v[26:29], s[30:31] offset:24 sc0 sc1// 0000000076F0: DF858018 1A1E1A0C
	s_waitcnt vmcnt(0)                                         // 0000000076F8: BF8C0F70
	v_cmp_eq_u64_e32 vcc, v[26:27], v[28:29]                   // 0000000076FC: 7DD4391A
	s_or_b64 s[34:35], vcc, s[34:35]                           // 000000007700: 87A2226A
	v_mov_b64_e32 v[28:29], v[26:27]                           // 000000007704: 7E38711A
	s_andn2_b64 exec, exec, s[34:35]                           // 000000007708: 89FE227E
	s_cbranch_execnz 65520                                     // 00000000770C: BF89FFF0 <__ockl_dm_alloc+0xdd0>
	s_or_b64 exec, exec, s[22:23]                              // 000000007710: 87FE167E
	s_or_b64 exec, exec, s[94:95]                              // 000000007714: 87FE5E7E
	s_waitcnt vmcnt(0)                                         // 000000007718: BF8C0F70
	v_readfirstlane_b32 s22, v2                                // 00000000771C: 7E2C0502
	v_readfirstlane_b32 s23, v3                                // 000000007720: 7E2E0503
	s_cmp_eq_u64 s[22:23], 0                                   // 000000007724: BF128016
	s_cbranch_scc1 368                                         // 000000007728: BF850170 <__ockl_dm_alloc+0x13ec>
	s_mov_b64 s[94:95], exec                                   // 00000000772C: BEDE017E
	v_mbcnt_lo_u32_b32 v2, exec_lo, 0                          // 000000007730: D28C0002 0001007E
	v_mbcnt_hi_u32_b32 v10, s95, v2                            // 000000007738: D28D000A 0002045F
	v_cmp_gt_u32_e32 vcc, s52, v10                             // 000000007740: 7D981434
	s_and_saveexec_b64 s[18:19], vcc                           // 000000007744: BE92206A
	s_cbranch_execz 16                                         // 000000007748: BF880010 <__ockl_dm_alloc+0xe8c>
	s_bcnt1_i32_b64 s30, s[94:95]                              // 00000000774C: BE9E0D5E
	v_lshlrev_b32_e32 v2, 3, v10                               // 000000007750: 24041483
	v_mov_b32_e32 v3, v12                                      // 000000007754: 7E06030C
	v_lshl_add_u64 v[2:3], s[22:23], 0, v[2:3]                 // 000000007758: D2080002 04090016
	s_lshl_b32 s20, s30, 3                                     // 000000007760: 8E14831E
	s_mov_b64 s[94:95], 0                                      // 000000007764: BEDE0180
	v_add_u32_e32 v10, s30, v10                                // 000000007768: 6814141E
	v_cmp_lt_u32_e32 vcc, s53, v10                             // 00000000776C: 7D921435
	global_store_dwordx2 v[2:3], v[54:55], off                 // 000000007770: DC748000 007F3602
	s_or_b64 s[94:95], vcc, s[94:95]                           // 000000007778: 87DE5E6A
	v_lshl_add_u64 v[2:3], v[2:3], 0, s[20:21]                 // 00000000777C: D2080002 00510102
	s_andn2_b64 exec, exec, s[94:95]                           // 000000007784: 89FE5E7E
	s_cbranch_execnz 65527                                     // 000000007788: BF89FFF7 <__ockl_dm_alloc+0xe68>
	s_or_b64 exec, exec, s[18:19]                              // 00000000778C: 87FE127E
	v_mov_b32_e32 v2, s70                                      // 000000007790: 7E040246
	s_and_saveexec_b64 s[18:19], s[16:17]                      // 000000007794: BE922010
	s_cbranch_execz 2                                          // 000000007798: BF880002 <__ockl_dm_alloc+0xea4>
	global_load_dword v2, v[80:81], off sc1                    // 00000000779C: DE508000 027F0050
	s_or_b64 exec, exec, s[18:19]                              // 0000000077A4: 87FE127E
	s_waitcnt vmcnt(0)                                         // 0000000077A8: BF8C0F70
	v_readfirstlane_b32 s70, v2                                // 0000000077AC: 7E8C0502
	s_cmp_lg_u32 s70, 0x10100                                  // 0000000077B0: BF07FF46 00010100
	s_mov_b64 s[18:19], -1                                     // 0000000077B8: BE9201C1
	s_cbranch_scc0 32                                          // 0000000077BC: BF840020 <__ockl_dm_alloc+0xf40>
	v_mov_b32_e32 v2, s69                                      // 0000000077C0: 7E040245
	s_and_saveexec_b64 s[18:19], s[16:17]                      // 0000000077C4: BE922010
	s_cbranch_execz 21                                         // 0000000077C8: BF880015 <__ockl_dm_alloc+0xf20>
	s_add_i32 s20, s70, 0xffffff00                             // 0000000077CC: 8114FF46 FFFFFF00
	s_lshr_b32 s20, s20, 8                                     // 0000000077D4: 8F148814
	v_mad_u64_u32 v[2:3], s[94:95], s20, 24, v[70:71]          // 0000000077D8: D1E85E02 05193014
	v_mov_b32_e32 v10, s22                                     // 0000000077E0: 7E140216
	v_mov_b32_e32 v11, s23                                     // 0000000077E4: 7E160217
	v_mov_b32_e32 v13, v12                                     // 0000000077E8: 7E1A030C
	global_atomic_cmpswap_x2 v[2:3], v[2:3], v[10:13], off sc0 // 0000000077EC: DD858000 027F0A02
	s_waitcnt vmcnt(0)                                         // 0000000077F4: BF8C0F70
	v_cmp_eq_u64_e32 vcc, 0, v[2:3]                            // 0000000077F8: 7DD40480
	v_mov_b32_e32 v2, s69                                      // 0000000077FC: 7E040245
	s_and_saveexec_b64 s[94:95], vcc                           // 000000007800: BEDE206A
	s_cbranch_execz 5                                          // 000000007804: BF880005 <__ockl_dm_alloc+0xf1c>
	buffer_wbl2 sc1                                            // 000000007808: E0A08000 00000000
	global_atomic_add v[80:81], v52, off                       // 000000007810: DD088000 007F3450
	v_mov_b32_e32 v2, 0                                        // 000000007818: 7E040280
	s_or_b64 exec, exec, s[94:95]                              // 00000000781C: 87FE5E7E
	s_or_b64 exec, exec, s[18:19]                              // 000000007820: 87FE127E
	v_readfirstlane_b32 s18, v2                                // 000000007824: 7E240502
	s_cmp_eq_u32 s18, 0                                        // 000000007828: BF068012
	s_cbranch_scc1 6                                           // 00000000782C: BF850006 <__ockl_dm_alloc+0xf48>
	s_mov_b64 s[94:95], 0                                      // 000000007830: BEDE0180
	s_mov_b32 s69, s18                                         // 000000007834: BEC50012
	s_sleep 2                                                  // 000000007838: BF8E0002
	s_branch 3                                                 // 00000000783C: BF820003 <__ockl_dm_alloc+0xf4c>
	s_mov_b64 s[94:95], -1                                     // 000000007840: BEDE01C1
	s_branch 2                                                 // 000000007844: BF820002 <__ockl_dm_alloc+0xf50>
	s_mov_b64 s[94:95], -1                                     // 000000007848: BEDE01C1
	s_mov_b64 s[18:19], 0                                      // 00000000784C: BE920180
	s_and_b64 vcc, exec, s[94:95]                              // 000000007850: 86EA5E7E
	s_cbranch_vccz 65486                                       // 000000007854: BF86FFCE <__ockl_dm_alloc+0xe90>
	s_mov_b32 s20, 0                                           // 000000007858: BE940080
	s_and_b64 vcc, exec, s[18:19]                              // 00000000785C: 86EA127E
	s_cbranch_vccz 289                                         // 000000007860: BF860121 <__ockl_dm_alloc+0x13e8>
	s_and_saveexec_b64 s[18:19], s[16:17]                      // 000000007864: BE922010
	s_cbranch_execz 285                                        // 000000007868: BF88011D <__ockl_dm_alloc+0x13e0>
	s_load_dwordx2 s[94:95], s[8:9], 0x50                      // 00000000786C: C0061784 00000050
	v_readfirstlane_b32 s16, v102                              // 000000007874: 7E200566
	v_mov_b64_e32 v[2:3], 0                                    // 000000007878: 7E047080
	s_nop 0                                                    // 00000000787C: BF800000
	v_cmp_eq_u32_e64 s[16:17], s16, v102                       // 000000007880: D0CA0010 0002CC10
	s_and_saveexec_b64 s[30:31], s[16:17]                      // 000000007888: BE9E2010
	s_cbranch_execz 65                                         // 00000000788C: BF880041 <__ockl_dm_alloc+0x1094>
	s_waitcnt lgkmcnt(0)                                       // 000000007890: BF8CC07F
	global_load_dwordx2 v[28:29], v12, s[94:95] offset:24 sc0 sc1// 000000007894: DE558018 1C5E000C
	s_waitcnt vmcnt(0)                                         // 00000000789C: BF8C0F70
	buffer_inv sc0 sc1                                         // 0000000078A0: E0A4C000 00000000
	global_load_dwordx2 v[2:3], v12, s[94:95] offset:40        // 0000000078A8: DC548028 025E000C
	global_load_dwordx2 v[10:11], v12, s[94:95]                // 0000000078B0: DC548000 0A5E000C
	s_waitcnt vmcnt(1)                                         // 0000000078B8: BF8C0F71
	v_and_b32_e32 v2, v2, v28                                  // 0000000078BC: 26043902
	v_and_b32_e32 v3, v3, v29                                  // 0000000078C0: 26063B03
	v_mul_lo_u32 v3, v3, 24                                    // 0000000078C4: D2850003 00013103
	v_mul_hi_u32 v13, v2, 24                                   // 0000000078CC: D286000D 00013102
	v_add_u32_e32 v3, v13, v3                                  // 0000000078D4: 6806070D
	v_mul_lo_u32 v2, v2, 24                                    // 0000000078D8: D2850002 00013102
	s_waitcnt vmcnt(0)                                         // 0000000078E0: BF8C0F70
	v_lshl_add_u64 v[2:3], v[10:11], 0, v[2:3]                 // 0000000078E4: D2080002 0409010A
	global_load_dwordx2 v[26:27], v[2:3], off sc0 sc1          // 0000000078EC: DE558000 1A7F0002
	s_waitcnt vmcnt(0)                                         // 0000000078F4: BF8C0F70
	global_atomic_cmpswap_x2 v[2:3], v12, v[26:29], s[94:95] offset:24 sc0 sc1// 0000000078F8: DF858018 025E1A0C
	s_waitcnt vmcnt(0)                                         // 000000007900: BF8C0F70
	buffer_inv sc0 sc1                                         // 000000007904: E0A4C000 00000000
	v_cmp_ne_u64_e32 vcc, v[2:3], v[28:29]                     // 00000000790C: 7DDA3902
	s_and_saveexec_b64 s[34:35], vcc                           // 000000007910: BEA2206A
	s_cbranch_execz 30                                         // 000000007914: BF88001E <__ockl_dm_alloc+0x1090>
	s_mov_b64 s[36:37], 0                                      // 000000007918: BEA40180
	s_sleep 1                                                  // 00000000791C: BF8E0001
	global_load_dwordx2 v[10:11], v12, s[94:95] offset:40      // 000000007920: DC548028 0A5E000C
	global_load_dwordx2 v[26:27], v12, s[94:95]                // 000000007928: DC548000 1A5E000C
	v_mov_b64_e32 v[28:29], v[2:3]                             // 000000007930: 7E387102
	s_waitcnt vmcnt(1)                                         // 000000007934: BF8C0F71
	v_and_b32_e32 v2, v10, v28                                 // 000000007938: 2604390A
	s_waitcnt vmcnt(0)                                         // 00000000793C: BF8C0F70
	v_mad_u64_u32 v[2:3], vcc, v2, 24, v[26:27]                // 000000007940: D1E86A02 04693102
	v_and_b32_e32 v11, v11, v29                                // 000000007948: 26163B0B
	v_mov_b32_e32 v10, v3                                      // 00000000794C: 7E140303
	v_mad_u64_u32 v[10:11], vcc, v11, 24, v[10:11]             // 000000007950: D1E86A0A 0429310B
	v_mov_b32_e32 v3, v10                                      // 000000007958: 7E06030A
	global_load_dwordx2 v[26:27], v[2:3], off sc0 sc1          // 00000000795C: DE558000 1A7F0002
	s_waitcnt vmcnt(0)                                         // 000000007964: BF8C0F70
	global_atomic_cmpswap_x2 v[2:3], v12, v[26:29], s[94:95] offset:24 sc0 sc1// 000000007968: DF858018 025E1A0C
	s_waitcnt vmcnt(0)                                         // 000000007970: BF8C0F70
	buffer_inv sc0 sc1                                         // 000000007974: E0A4C000 00000000
	v_cmp_eq_u64_e32 vcc, v[2:3], v[28:29]                     // 00000000797C: 7DD43902
	s_or_b64 s[36:37], vcc, s[36:37]                           // 000000007980: 87A4246A
	s_andn2_b64 exec, exec, s[36:37]                           // 000000007984: 89FE247E
	s_cbranch_execnz 65508                                     // 000000007988: BF89FFE4 <__ockl_dm_alloc+0x101c>
	s_or_b64 exec, exec, s[36:37]                              // 00000000798C: 87FE247E
	s_or_b64 exec, exec, s[34:35]                              // 000000007990: 87FE227E
	s_or_b64 exec, exec, s[30:31]                              // 000000007994: 87FE1E7E
	s_waitcnt lgkmcnt(0)                                       // 000000007998: BF8CC07F
	global_load_dwordx2 v[10:11], v12, s[94:95] offset:40      // 00000000799C: DC548028 0A5E000C
	global_load_dwordx4 v[26:29], v12, s[94:95]                // 0000000079A4: DC5C8000 1A5E000C
	v_readfirstlane_b32 s31, v3                                // 0000000079AC: 7E3E0503
	v_readfirstlane_b32 s30, v2                                // 0000000079B0: 7E3C0502
	s_mov_b64 vcc, exec                                        // 0000000079B4: BEEA017E
	s_waitcnt vmcnt(1)                                         // 0000000079B8: BF8C0F71
	v_readfirstlane_b32 s34, v10                               // 0000000079BC: 7E44050A
	v_readfirstlane_b32 s35, v11                               // 0000000079C0: 7E46050B
	s_and_b64 s[34:35], s[34:35], s[30:31]                     // 0000000079C4: 86A21E22
	s_mul_i32 s20, s35, 24                                     // 0000000079C8: 92149823
	s_mul_hi_u32 s36, s34, 24                                  // 0000000079CC: 96249822
	s_add_i32 s37, s36, s20                                    // 0000000079D0: 81251424
	s_mul_i32 s36, s34, 24                                     // 0000000079D4: 92249822
	s_waitcnt vmcnt(0)                                         // 0000000079D8: BF8C0F70
	v_lshl_add_u64 v[10:11], v[26:27], 0, s[36:37]             // 0000000079DC: D208000A 0091011A
	s_and_saveexec_b64 s[36:37], s[16:17]                      // 0000000079E4: BEA42010
	s_cbranch_execz 3                                          // 0000000079E8: BF880003 <__ockl_dm_alloc+0x10f8>
	v_mov_b64_e32 v[2:3], vcc                                  // 0000000079EC: 7E04706A
	global_store_dwordx4 v[10:11], v[2:5], off offset:8        // 0000000079F0: DC7C8008 007F020A
	s_or_b64 exec, exec, s[36:37]                              // 0000000079F8: 87FE247E
	s_lshl_b64 vcc, s[34:35], 12                               // 0000000079FC: 8EEA8C22
	v_lshl_add_u64 v[2:3], v[28:29], 0, vcc                    // 000000007A00: D2080002 01A9011C
	v_mov_b64_e32 v[28:29], s[22:23]                           // 000000007A08: 7E387016
	s_mov_b32 s22, s21                                         // 000000007A0C: BE960015
	s_mov_b32 s23, s21                                         // 000000007A10: BE970015
	s_mov_b32 s20, s21                                         // 000000007A14: BE940015
	v_mov_b64_e32 v[98:99], s[22:23]                           // 000000007A18: 7EC47016
	v_lshlrev_b32_e32 v13, 6, v102                             // 000000007A1C: 241ACC86
	v_readfirstlane_b32 s34, v2                                // 000000007A20: 7E440502
	v_readfirstlane_b32 s35, v3                                // 000000007A24: 7E460503
	v_mov_b64_e32 v[96:97], s[20:21]                           // 000000007A28: 7EC07014
	s_nop 3                                                    // 000000007A2C: BF800003
	global_store_dwordx2 v13, v[28:29], s[34:35]               // 000000007A30: DC748000 00221C0D
	global_store_dwordx4 v13, v[96:99], s[34:35] offset:8      // 000000007A38: DC7C8008 0022600D
	global_store_dwordx4 v13, v[96:99], s[34:35] offset:24     // 000000007A40: DC7C8018 0022600D
	global_store_dwordx4 v13, v[96:99], s[34:35] offset:40     // 000000007A48: DC7C8028 0022600D
	global_store_dwordx2 v13, v[54:55], s[34:35] offset:56     // 000000007A50: DC748038 0022360D
	s_and_saveexec_b64 s[22:23], s[16:17]                      // 000000007A58: BE962010
	s_cbranch_execz 84                                         // 000000007A5C: BF880054 <__ockl_dm_alloc+0x12b0>
	global_load_dwordx2 v[98:99], v12, s[94:95] offset:32 sc0 sc1// 000000007A60: DE558020 625E000C
	global_load_dwordx2 v[2:3], v12, s[94:95] offset:40        // 000000007A68: DC548028 025E000C
	v_mov_b32_e32 v96, s30                                     // 000000007A70: 7EC0021E
	v_mov_b32_e32 v97, s31                                     // 000000007A74: 7EC2021F
	s_waitcnt vmcnt(0)                                         // 000000007A78: BF8C0F70
	v_and_b32_e32 v2, s30, v2                                  // 000000007A7C: 2604041E
	v_and_b32_e32 v3, s31, v3                                  // 000000007A80: 2606061F
	v_mul_lo_u32 v3, v3, 24                                    // 000000007A84: D2850003 00013103
	v_mul_hi_u32 v13, v2, 24                                   // 000000007A8C: D286000D 00013102
	v_mul_lo_u32 v2, v2, 24                                    // 000000007A94: D2850002 00013102
	v_add_u32_e32 v3, v13, v3                                  // 000000007A9C: 6806070D
	v_lshl_add_u64 v[2:3], v[26:27], 0, v[2:3]                 // 000000007AA0: D2080002 0409011A
	global_store_dwordx2 v[2:3], v[98:99], off                 // 000000007AA8: DC748000 007F6202
	buffer_wbl2 sc0 sc1                                        // 000000007AB0: E0A0C000 00000000
	s_waitcnt vmcnt(0)                                         // 000000007AB8: BF8C0F70
	global_atomic_cmpswap_x2 v[28:29], v12, v[96:99], s[94:95] offset:32 sc0 sc1// 000000007ABC: DF858020 1C5E600C
	s_waitcnt vmcnt(0)                                         // 000000007AC4: BF8C0F70
	v_cmp_ne_u64_e32 vcc, v[28:29], v[98:99]                   // 000000007AC8: 7DDAC51C
	s_and_saveexec_b64 s[34:35], vcc                           // 000000007ACC: BEA2206A
	s_cbranch_execz 17                                         // 000000007AD0: BF880011 <__ockl_dm_alloc+0x1218>
	s_mov_b64 s[36:37], 0                                      // 000000007AD4: BEA40180
	s_sleep 1                                                  // 000000007AD8: BF8E0001
	global_store_dwordx2 v[2:3], v[28:29], off                 // 000000007ADC: DC748000 007F1C02
	v_mov_b32_e32 v26, s30                                     // 000000007AE4: 7E34021E
	v_mov_b32_e32 v27, s31                                     // 000000007AE8: 7E36021F
	buffer_wbl2 sc0 sc1                                        // 000000007AEC: E0A0C000 00000000
	s_waitcnt vmcnt(0)                                         // 000000007AF4: BF8C0F70
	global_atomic_cmpswap_x2 v[26:27], v12, v[26:29], s[94:95] offset:32 sc0 sc1// 000000007AF8: DF858020 1A5E1A0C
	s_waitcnt vmcnt(0)                                         // 000000007B00: BF8C0F70
	v_cmp_eq_u64_e32 vcc, v[26:27], v[28:29]                   // 000000007B04: 7DD4391A
	s_or_b64 s[36:37], vcc, s[36:37]                           // 000000007B08: 87A4246A
	v_mov_b64_e32 v[28:29], v[26:27]                           // 000000007B0C: 7E38711A
	s_andn2_b64 exec, exec, s[36:37]                           // 000000007B10: 89FE247E
	s_cbranch_execnz 65520                                     // 000000007B14: BF89FFF0 <__ockl_dm_alloc+0x11d8>
	s_or_b64 exec, exec, s[34:35]                              // 000000007B18: 87FE227E
	global_load_dwordx2 v[2:3], v12, s[94:95] offset:16        // 000000007B1C: DC548010 025E000C
	s_mov_b64 s[36:37], exec                                   // 000000007B24: BEA4017E
	v_mbcnt_lo_u32_b32 v13, s36, 0                             // 000000007B28: D28C000D 00010024
	v_mbcnt_hi_u32_b32 v13, s37, v13                           // 000000007B30: D28D000D 00021A25
	v_cmp_eq_u32_e32 vcc, 0, v13                               // 000000007B38: 7D941A80
	s_and_saveexec_b64 s[34:35], vcc                           // 000000007B3C: BEA2206A
	s_cbranch_execz 8                                          // 000000007B40: BF880008 <__ockl_dm_alloc+0x1264>
	s_bcnt1_i32_b64 s20, s[36:37]                              // 000000007B44: BE940D24
	v_mov_b32_e32 v26, s20                                     // 000000007B48: 7E340214
	v_mov_b32_e32 v27, v12                                     // 000000007B4C: 7E36030C
	buffer_wbl2 sc0 sc1                                        // 000000007B50: E0A0C000 00000000
	s_waitcnt vmcnt(0)                                         // 000000007B58: BF8C0F70
	global_atomic_add_x2 v[2:3], v[26:27], off offset:8 sc1    // 000000007B5C: DF888008 007F1A02
	s_or_b64 exec, exec, s[34:35]                              // 000000007B64: 87FE227E
	s_waitcnt vmcnt(0)                                         // 000000007B68: BF8C0F70
	global_load_dwordx2 v[26:27], v[2:3], off offset:16        // 000000007B6C: DC548010 1A7F0002
	s_waitcnt vmcnt(0)                                         // 000000007B74: BF8C0F70
	v_cmp_eq_u64_e32 vcc, 0, v[26:27]                          // 000000007B78: 7DD43480
	s_cbranch_vccnz 12                                         // 000000007B7C: BF87000C <__ockl_dm_alloc+0x12b0>
	global_load_dword v2, v[2:3], off offset:24                // 000000007B80: DC508018 027F0002
	v_mov_b32_e32 v3, v12                                      // 000000007B88: 7E06030C
	s_waitcnt vmcnt(0)                                         // 000000007B8C: BF8C0F70
	v_readfirstlane_b32 s20, v2                                // 000000007B90: 7E280502
	s_and_b32 m0, s20, 0xffffff                                // 000000007B94: 867CFF14 00FFFFFF
	buffer_wbl2 sc0 sc1                                        // 000000007B9C: E0A0C000 00000000
	global_store_dwordx2 v[26:27], v[2:3], off sc0 sc1         // 000000007BA4: DE758000 007F021A
	s_sendmsg sendmsg(MSG_INTERRUPT)                           // 000000007BAC: BF900001
	s_or_b64 exec, exec, s[22:23]                              // 000000007BB0: 87FE167E
	v_mov_b32_e32 v2, 1                                        // 000000007BB4: 7E040281
	s_and_saveexec_b64 s[22:23], s[16:17]                      // 000000007BB8: BE962010
	s_cbranch_execz 6                                          // 000000007BBC: BF880006 <__ockl_dm_alloc+0x12d8>
	global_load_dword v2, v[10:11], off offset:20 sc0 sc1      // 000000007BC0: DE518014 027F000A
	s_waitcnt vmcnt(0)                                         // 000000007BC8: BF8C0F70
	buffer_inv sc0 sc1                                         // 000000007BCC: E0A4C000 00000000
	v_and_b32_e32 v2, 1, v2                                    // 000000007BD4: 26040481
	s_or_b64 exec, exec, s[22:23]                              // 000000007BD8: 87FE167E
	v_readfirstlane_b32 s20, v2                                // 000000007BDC: 7E280502
	s_cmp_eq_u32 s20, 0                                        // 000000007BE0: BF068014
	s_cbranch_scc1 3                                           // 000000007BE4: BF850003 <__ockl_dm_alloc+0x12f4>
	s_mov_b64 s[22:23], 0                                      // 000000007BE8: BE960180
	s_sleep 1                                                  // 000000007BEC: BF8E0001
	s_branch 1                                                 // 000000007BF0: BF820001 <__ockl_dm_alloc+0x12f8>
	s_mov_b64 s[22:23], -1                                     // 000000007BF4: BE9601C1
	s_andn2_b64 vcc, exec, s[22:23]                            // 000000007BF8: 89EA167E
	s_cbranch_vccnz 65517                                      // 000000007BFC: BF87FFED <__ockl_dm_alloc+0x12b4>
	s_and_b64 exec, exec, s[16:17]                             // 000000007C00: 86FE107E
	s_cbranch_execz 54                                         // 000000007C04: BF880036 <__ockl_dm_alloc+0x13e0>
	global_load_dwordx2 v[2:3], v12, s[94:95] offset:40        // 000000007C08: DC548028 025E000C
	global_load_dwordx2 v[98:99], v12, s[94:95] offset:24 sc0 sc1// 000000007C10: DE558018 625E000C
	global_load_dwordx2 v[10:11], v12, s[94:95]                // 000000007C18: DC548000 0A5E000C
	s_waitcnt vmcnt(2)                                         // 000000007C20: BF8C0F72
	v_readfirstlane_b32 s22, v2                                // 000000007C24: 7E2C0502
	v_readfirstlane_b32 s23, v3                                // 000000007C28: 7E2E0503
	s_add_u32 s20, s22, 1                                      // 000000007C2C: 80148116
	s_addc_u32 vcc_lo, s23, 0                                  // 000000007C30: 826A8017
	s_add_u32 s16, s20, s30                                    // 000000007C34: 80101E14
	s_addc_u32 s17, vcc_lo, s31                                // 000000007C38: 82111F6A
	s_cmp_eq_u64 s[16:17], 0                                   // 000000007C3C: BF128010
	s_cselect_b32 s17, vcc_lo, s17                             // 000000007C40: 8511116A
	s_cselect_b32 s16, s20, s16                                // 000000007C44: 85101014
	s_and_b64 s[22:23], s[16:17], s[22:23]                     // 000000007C48: 86961610
	s_mul_i32 s20, s23, 24                                     // 000000007C4C: 92149817
	s_mul_hi_u32 s23, s22, 24                                  // 000000007C50: 96179816
	s_mul_i32 s22, s22, 24                                     // 000000007C54: 92169816
	s_add_i32 s23, s23, s20                                    // 000000007C58: 81171417
	s_waitcnt vmcnt(0)                                         // 000000007C5C: BF8C0F70
	v_lshl_add_u64 v[2:3], v[10:11], 0, s[22:23]               // 000000007C60: D2080002 0059010A
	v_mov_b32_e32 v96, s16                                     // 000000007C68: 7EC00210
	global_store_dwordx2 v[2:3], v[98:99], off                 // 000000007C6C: DC748000 007F6202
	v_mov_b32_e32 v97, s17                                     // 000000007C74: 7EC20211
	buffer_wbl2 sc0 sc1                                        // 000000007C78: E0A0C000 00000000
	s_waitcnt vmcnt(0)                                         // 000000007C80: BF8C0F70
	global_atomic_cmpswap_x2 v[28:29], v12, v[96:99], s[94:95] offset:24 sc0 sc1// 000000007C84: DF858018 1C5E600C
	s_waitcnt vmcnt(0)                                         // 000000007C8C: BF8C0F70
	v_cmp_ne_u64_e32 vcc, v[28:29], v[98:99]                   // 000000007C90: 7DDAC51C
	s_and_b64 exec, exec, vcc                                  // 000000007C94: 86FE6A7E
	s_cbranch_execz 17                                         // 000000007C98: BF880011 <__ockl_dm_alloc+0x13e0>
	s_mov_b64 s[22:23], 0                                      // 000000007C9C: BE960180
	s_sleep 1                                                  // 000000007CA0: BF8E0001
	global_store_dwordx2 v[2:3], v[28:29], off                 // 000000007CA4: DC748000 007F1C02
	v_mov_b32_e32 v26, s16                                     // 000000007CAC: 7E340210
	v_mov_b32_e32 v27, s17                                     // 000000007CB0: 7E360211
	buffer_wbl2 sc0 sc1                                        // 000000007CB4: E0A0C000 00000000
	s_waitcnt vmcnt(0)                                         // 000000007CBC: BF8C0F70
	global_atomic_cmpswap_x2 v[10:11], v12, v[26:29], s[94:95] offset:24 sc0 sc1// 000000007CC0: DF858018 0A5E1A0C
	s_waitcnt vmcnt(0)                                         // 000000007CC8: BF8C0F70
	v_cmp_eq_u64_e32 vcc, v[10:11], v[28:29]                   // 000000007CCC: 7DD4390A
	s_or_b64 s[22:23], vcc, s[22:23]                           // 000000007CD0: 8796166A
	v_mov_b64_e32 v[28:29], v[10:11]                           // 000000007CD4: 7E38710A
	s_andn2_b64 exec, exec, s[22:23]                           // 000000007CD8: 89FE167E
	s_cbranch_execnz 65520                                     // 000000007CDC: BF89FFF0 <__ockl_dm_alloc+0x13a0>
	s_or_b64 exec, exec, s[18:19]                              // 000000007CE0: 87FE127E
	s_mov_b32 s20, s69                                         // 000000007CE4: BE940045
	s_mov_b32 s69, s20                                         // 000000007CE8: BEC50014
	s_mov_b32 s20, s69                                         // 000000007CEC: BE940045
	s_cmp_eq_u32 s20, 0                                        // 000000007CF0: BF068014
	s_cselect_b64 s[16:17], -1, 0                              // 000000007CF4: 859080C1
	s_and_b64 vcc, exec, s[16:17]                              // 000000007CF8: 86EA107E
	s_cbranch_vccnz 121                                        // 000000007CFC: BF870079 <__ockl_dm_alloc+0x15e4>
	v_mbcnt_lo_u32_b32 v2, exec_lo, 0                          // 000000007D00: D28C0002 0001007E
	v_mbcnt_hi_u32_b32 v2, exec_hi, v2                         // 000000007D08: D28D0002 0002047F
	v_cmp_eq_u32_e32 vcc, 0, v2                                // 000000007D10: 7D940480
	s_and_saveexec_b64 s[18:19], vcc                           // 000000007D14: BE92206A
	s_cbranch_execz 103                                        // 000000007D18: BF880067 <__ockl_dm_alloc+0x15b8>
	global_load_dwordx2 v[2:3], v[82:83], off sc1              // 000000007D1C: DE548000 027F0052
	s_memrealtime s[22:23]                                     // 000000007D24: C0940580 00000000
	s_waitcnt lgkmcnt(0)                                       // 000000007D2C: BF8CC07F
	v_mov_b32_e32 v10, s23                                     // 000000007D30: 7E140217
	s_waitcnt vmcnt(0)                                         // 000000007D34: BF8C0F70
	v_sub_co_u32_e32 v2, vcc, s22, v2                          // 000000007D38: 34040416
	s_nop 1                                                    // 000000007D3C: BF800001
	v_subb_co_u32_e32 v3, vcc, v10, v3, vcc                    // 000000007D40: 3A06070A
	v_cmp_gt_u64_e32 vcc, s[62:63], v[2:3]                     // 000000007D44: 7DD8043E
	s_and_b64 exec, exec, vcc                                  // 000000007D48: 86FE6A7E
	s_cbranch_execz 90                                         // 000000007D4C: BF88005A <__ockl_dm_alloc+0x15b8>
	s_memrealtime s[94:95]                                     // 000000007D50: C0941780 00000000
	v_readfirstlane_b32 s22, v2                                // 000000007D58: 7E2C0502
	s_sub_i32 s22, 0x7530, s22                                 // 000000007D5C: 819616FF 00007530
	s_waitcnt lgkmcnt(0)                                       // 000000007D64: BF8CC07F
	s_add_u32 s22, s22, s94                                    // 000000007D68: 80165E16
	s_addc_u32 s23, 0, s95                                     // 000000007D6C: 82175F80
	s_add_u32 vcc_lo, s94, 0x659                               // 000000007D70: 806AFF5E 00000659
	s_addc_u32 vcc_hi, 0, s95                                  // 000000007D78: 826B5F80
	v_mov_b64_e32 v[2:3], vcc                                  // 000000007D7C: 7E04706A
	v_cmp_le_u64_e32 vcc, s[22:23], v[2:3]                     // 000000007D80: 7DD60416
	s_cbranch_vccnz 11                                         // 000000007D84: BF87000B <__ockl_dm_alloc+0x14b4>
	s_sleep 0x7f                                               // 000000007D88: BF8E007F
	s_memrealtime s[94:95]                                     // 000000007D8C: C0941780 00000000
	s_waitcnt lgkmcnt(0)                                       // 000000007D94: BF8CC07F
	s_add_u32 vcc_lo, s94, 0x659                               // 000000007D98: 806AFF5E 00000659
	s_addc_u32 vcc_hi, s95, 0                                  // 000000007DA0: 826B805F
	s_branch 65525                                             // 000000007DA4: BF82FFF5 <__ockl_dm_alloc+0x147c>
	s_sleep 63                                                 // 000000007DA8: BF8E003F
	s_memrealtime s[94:95]                                     // 000000007DAC: C0941780 00000000
	s_waitcnt lgkmcnt(0)                                       // 000000007DB4: BF8CC07F
	s_add_u32 vcc_lo, s94, 0x326                               // 000000007DB8: 806AFF5E 00000326
	s_addc_u32 vcc_hi, s95, 0                                  // 000000007DC0: 826B805F
	v_mov_b64_e32 v[2:3], vcc                                  // 000000007DC4: 7E04706A
	v_cmp_le_u64_e32 vcc, s[22:23], v[2:3]                     // 000000007DC8: 7DD60416
	s_cbranch_vccz 65526                                       // 000000007DCC: BF86FFF6 <__ockl_dm_alloc+0x14a8>
	s_add_u32 vcc_lo, s94, 0x18c                               // 000000007DD0: 806AFF5E 0000018C
	s_addc_u32 vcc_hi, s95, 0                                  // 000000007DD8: 826B805F
	v_mov_b64_e32 v[2:3], vcc                                  // 000000007DDC: 7E04706A
	v_cmp_le_u64_e32 vcc, s[22:23], v[2:3]                     // 000000007DE0: 7DD60416
	s_cbranch_vccnz 14                                         // 000000007DE4: BF87000E <__ockl_dm_alloc+0x1520>
	s_sleep 31                                                 // 000000007DE8: BF8E001F
	s_memrealtime s[94:95]                                     // 000000007DEC: C0941780 00000000
	s_waitcnt lgkmcnt(0)                                       // 000000007DF4: BF8CC07F
	s_add_u32 vcc_lo, s94, 0x18c                               // 000000007DF8: 806AFF5E 0000018C
	s_addc_u32 vcc_hi, s95, 0                                  // 000000007E00: 826B805F
	v_mov_b64_e32 v[2:3], vcc                                  // 000000007E04: 7E04706A
	v_cmp_gt_u64_e32 vcc, s[22:23], v[2:3]                     // 000000007E08: 7DD80416
	s_cbranch_vccnz 65526                                      // 000000007E0C: BF87FFF6 <__ockl_dm_alloc+0x14e8>
	s_branch 3                                                 // 000000007E10: BF820003 <__ockl_dm_alloc+0x1520>
	s_sleep 15                                                 // 000000007E14: BF8E000F
	s_memrealtime s[94:95]                                     // 000000007E18: C0941780 00000000
	s_waitcnt lgkmcnt(0)                                       // 000000007E20: BF8CC07F
	s_add_u32 vcc_lo, s94, 0xc0                                // 000000007E24: 806AFF5E 000000C0
	s_addc_u32 vcc_hi, s95, 0                                  // 000000007E2C: 826B805F
	v_mov_b64_e32 v[2:3], vcc                                  // 000000007E30: 7E04706A
	v_cmp_le_u64_e32 vcc, s[22:23], v[2:3]                     // 000000007E34: 7DD60416
	s_cbranch_vccz 65526                                       // 000000007E38: BF86FFF6 <__ockl_dm_alloc+0x1514>
	s_branch 3                                                 // 000000007E3C: BF820003 <__ockl_dm_alloc+0x154c>
	s_sleep 7                                                  // 000000007E40: BF8E0007
	s_memrealtime s[94:95]                                     // 000000007E44: C0941780 00000000
	s_waitcnt lgkmcnt(0)                                       // 000000007E4C: BF8CC07F
	s_add_u32 vcc_lo, s94, 0x59                                // 000000007E50: 806AFF5E 00000059
	s_addc_u32 vcc_hi, s95, 0                                  // 000000007E58: 826B805F
	v_mov_b64_e32 v[2:3], vcc                                  // 000000007E5C: 7E04706A
	v_cmp_le_u64_e32 vcc, s[22:23], v[2:3]                     // 000000007E60: 7DD60416
	s_cbranch_vccz 65526                                       // 000000007E64: BF86FFF6 <__ockl_dm_alloc+0x1540>
	s_branch 3                                                 // 000000007E68: BF820003 <__ockl_dm_alloc+0x1578>
	s_sleep 3                                                  // 000000007E6C: BF8E0003
	s_memrealtime s[94:95]                                     // 000000007E70: C0941780 00000000
	s_waitcnt lgkmcnt(0)                                       // 000000007E78: BF8CC07F
	s_add_u32 vcc_lo, s94, 38                                  // 000000007E7C: 806AA65E
	s_addc_u32 vcc_hi, s95, 0                                  // 000000007E80: 826B805F
	v_mov_b64_e32 v[2:3], vcc                                  // 000000007E84: 7E04706A
	v_cmp_le_u64_e32 vcc, s[22:23], v[2:3]                     // 000000007E88: 7DD60416
	s_cbranch_vccz 65527                                       // 000000007E8C: BF86FFF7 <__ockl_dm_alloc+0x156c>
	v_mov_b64_e32 v[2:3], s[94:95]                             // 000000007E90: 7E04705E
	v_cmp_le_u64_e32 vcc, s[22:23], v[2:3]                     // 000000007E94: 7DD60416
	s_cbranch_vccnz 7                                          // 000000007E98: BF870007 <__ockl_dm_alloc+0x15b8>
	s_sleep 1                                                  // 000000007E9C: BF8E0001
	s_memrealtime s[94:95]                                     // 000000007EA0: C0941780 00000000
	s_waitcnt lgkmcnt(0)                                       // 000000007EA8: BF8CC07F
	v_mov_b64_e32 v[2:3], s[94:95]                             // 000000007EAC: 7E04705E
	v_cmp_gt_u64_e32 vcc, s[22:23], v[2:3]                     // 000000007EB0: 7DD80416
	s_cbranch_vccnz 65529                                      // 000000007EB4: BF87FFF9 <__ockl_dm_alloc+0x159c>
	s_or_b64 exec, exec, s[18:19]                              // 000000007EB8: 87FE127E
	s_cmp_lg_u32 s20, 2                                        // 000000007EBC: BF078214
	s_cselect_b64 s[18:19], -1, 0                              // 000000007EC0: 859280C1
	v_cndmask_b32_e64 v86, 0, 1, s[18:19]                      // 000000007EC4: D1000056 00490280
	v_mov_b32_e32 v87, s21                                     // 000000007ECC: 7EAE0215
	s_branch 4                                                 // 000000007ED0: BF820004 <__ockl_dm_alloc+0x15e4>
	s_mov_b64 s[22:23], 0                                      // 000000007ED4: BE960180
	v_mov_b64_e32 v[86:87], 0                                  // 000000007ED8: 7EAC7080
	s_branch 38                                                // 000000007EDC: BF820026 <__ockl_dm_alloc+0x1678>
	s_mov_b64 s[16:17], -1                                     // 000000007EE0: BE9001C1
	s_mov_b64 s[22:23], 0                                      // 000000007EE4: BE960180
	s_and_b64 vcc, exec, s[16:17]                              // 000000007EE8: 86EA107E
	s_cbranch_vccz 34                                          // 000000007EEC: BF860022 <__ockl_dm_alloc+0x1678>
	v_mov_b32_e32 v2, 1                                        // 000000007EF0: 7E040281
	s_and_saveexec_b64 s[16:17], s[14:15]                      // 000000007EF4: BE90200E
	s_cbranch_execz 24                                         // 000000007EF8: BF880018 <__ockl_dm_alloc+0x165c>
	global_load_dwordx2 v[28:29], v[84:85], off sc1            // 000000007EFC: DE548000 1C7F0054
	s_memrealtime s[22:23]                                     // 000000007F04: C0940580 00000000
	s_waitcnt lgkmcnt(0)                                       // 000000007F0C: BF8CC07F
	v_mov_b32_e32 v3, s23                                      // 000000007F10: 7E060217
	s_waitcnt vmcnt(0)                                         // 000000007F14: BF8C0F70
	v_sub_co_u32_e32 v2, vcc, s22, v28                         // 000000007F18: 34043816
	s_nop 1                                                    // 000000007F1C: BF800001
	v_subb_co_u32_e32 v3, vcc, v3, v29, vcc                    // 000000007F20: 3A063B03
	v_cmp_lt_u64_e32 vcc, s[72:73], v[2:3]                     // 000000007F24: 7DD20448
	v_mov_b32_e32 v2, 1                                        // 000000007F28: 7E040281
	s_and_saveexec_b64 s[18:19], vcc                           // 000000007F2C: BE92206A
	s_cbranch_execz 9                                          // 000000007F30: BF880009 <__ockl_dm_alloc+0x1658>
	v_mov_b32_e32 v26, s22                                     // 000000007F34: 7E340216
	v_mov_b32_e32 v27, s23                                     // 000000007F38: 7E360217
	global_atomic_cmpswap_x2 v[2:3], v[84:85], v[26:29], off sc0// 000000007F3C: DD858000 027F1A54
	s_waitcnt vmcnt(0)                                         // 000000007F44: BF8C0F70
	v_cmp_ne_u64_e32 vcc, v[2:3], v[28:29]                     // 000000007F48: 7DDA3902
	s_nop 1                                                    // 000000007F4C: BF800001
	v_cndmask_b32_e64 v2, 0, 1, vcc                            // 000000007F50: D1000002 01A90280
	s_or_b64 exec, exec, s[18:19]                              // 000000007F58: 87FE127E
	s_or_b64 exec, exec, s[16:17]                              // 000000007F5C: 87FE107E
	v_readfirstlane_b32 s20, v2                                // 000000007F60: 7E280502
	s_mov_b64 s[22:23], 0                                      // 000000007F64: BE960180
	s_cmp_lg_u64 s[20:21], 0                                   // 000000007F68: BF138014
	v_mov_b64_e32 v[10:11], s[20:21]                           // 000000007F6C: 7E147014
	s_cbranch_scc0 5                                           // 000000007F70: BF840005 <__ockl_dm_alloc+0x1688>
	v_mov_b64_e32 v[86:87], v[10:11]                           // 000000007F74: 7EAC710A
	s_xor_b64 s[16:17], s[22:23], -1                           // 000000007F78: 8890C116
	s_andn2_b64 vcc, exec, s[16:17]                            // 000000007F7C: 89EA107E
	s_cbranch_vccnz 64629                                      // 000000007F80: BF87FC75 <__ockl_dm_alloc+0x858>
	s_branch 830                                               // 000000007F84: BF82033E <__ockl_dm_alloc+0x2380>
	v_mov_b64_e32 v[10:11], 0                                  // 000000007F88: 7E147080
	v_mov_b64_e32 v[2:3], 0                                    // 000000007F8C: 7E047080
	s_and_saveexec_b64 s[18:19], s[14:15]                      // 000000007F90: BE92200E
	s_cbranch_execz 324                                        // 000000007F94: BF880144 <__ockl_dm_alloc+0x1ba8>
	global_load_dwordx2 v[2:3], v12, s[56:57] sc1              // 000000007F98: DE548000 0238000C
	global_load_dwordx2 v[26:27], v12, s[58:59]                // 000000007FA0: DC548000 1A3A000C
	s_mov_b64 s[16:17], -1                                     // 000000007FA8: BE9001C1
	s_waitcnt vmcnt(0)                                         // 000000007FAC: BF8C0F70
	v_cmp_ge_u64_e32 vcc, v[2:3], v[26:27]                     // 000000007FB0: 7DDC3502
	s_cbranch_vccnz 25                                         // 000000007FB4: BF870019 <__ockl_dm_alloc+0x171c>
	s_mov_b64 s[22:23], exec                                   // 000000007FB8: BE96017E
	v_mbcnt_lo_u32_b32 v2, s22, 0                              // 000000007FBC: D28C0002 00010016
	v_mbcnt_hi_u32_b32 v13, s23, v2                            // 000000007FC4: D28D000D 00020417
	v_cmp_eq_u32_e32 vcc, 0, v13                               // 000000007FCC: 7D941A80
	s_and_saveexec_b64 s[16:17], vcc                           // 000000007FD0: BE90206A
	s_cbranch_execz 6                                          // 000000007FD4: BF880006 <__ockl_dm_alloc+0x16f0>
	s_bcnt1_i32_b64 s20, s[22:23]                              // 000000007FD8: BE940D16
	s_lshl_b32 s20, s20, 21                                    // 000000007FDC: 8E149514
	v_mov_b32_e32 v2, s20                                      // 000000007FE0: 7E040214
	v_mov_b32_e32 v3, v12                                      // 000000007FE4: 7E06030C
	global_atomic_add_x2 v[2:3], v12, v[2:3], s[56:57] sc0     // 000000007FE8: DD898000 0238020C
	s_or_b64 exec, exec, s[16:17]                              // 000000007FF0: 87FE107E
	s_waitcnt vmcnt(0)                                         // 000000007FF4: BF8C0F70
	v_readfirstlane_b32 s16, v3                                // 000000007FF8: 7E200503
	v_readfirstlane_b32 s17, v2                                // 000000007FFC: 7E220502
	s_nop 0                                                    // 000000008000: BF800000
	v_mov_b32_e32 v3, s16                                      // 000000008004: 7E060210
	v_mov_b32_e32 v2, s17                                      // 000000008008: 7E040211
	v_mad_u64_u32 v[2:3], s[16:17], v13, s54, v[2:3]           // 00000000800C: D1E81002 04086D0D
	v_cmp_ge_u64_e64 s[16:17], v[2:3], v[26:27]                // 000000008014: D0EE0010 00023502
	s_and_saveexec_b64 s[94:95], s[16:17]                      // 00000000801C: BEDE2010
	s_cbranch_execz 288                                        // 000000008020: BF880120 <__ockl_dm_alloc+0x1ba4>
	s_load_dwordx2 s[30:31], s[8:9], 0x50                      // 000000008024: C0060784 00000050
	v_readfirstlane_b32 s16, v102                              // 00000000802C: 7E200566
	v_mov_b64_e32 v[2:3], 0                                    // 000000008030: 7E047080
	s_nop 0                                                    // 000000008034: BF800000
	v_cmp_eq_u32_e64 s[16:17], s16, v102                       // 000000008038: D0CA0010 0002CC10
	s_and_saveexec_b64 s[22:23], s[16:17]                      // 000000008040: BE962010
	s_cbranch_execz 65                                         // 000000008044: BF880041 <__ockl_dm_alloc+0x184c>
	s_waitcnt lgkmcnt(0)                                       // 000000008048: BF8CC07F
	global_load_dwordx2 v[28:29], v12, s[30:31] offset:24 sc0 sc1// 00000000804C: DE558018 1C1E000C
	s_waitcnt vmcnt(0)                                         // 000000008054: BF8C0F70
	buffer_inv sc0 sc1                                         // 000000008058: E0A4C000 00000000
	global_load_dwordx2 v[2:3], v12, s[30:31] offset:40        // 000000008060: DC548028 021E000C
	global_load_dwordx2 v[26:27], v12, s[30:31]                // 000000008068: DC548000 1A1E000C
	s_waitcnt vmcnt(1)                                         // 000000008070: BF8C0F71
	v_and_b32_e32 v2, v2, v28                                  // 000000008074: 26043902
	v_and_b32_e32 v3, v3, v29                                  // 000000008078: 26063B03
	v_mul_lo_u32 v3, v3, 24                                    // 00000000807C: D2850003 00013103
	v_mul_hi_u32 v13, v2, 24                                   // 000000008084: D286000D 00013102
	v_add_u32_e32 v3, v13, v3                                  // 00000000808C: 6806070D
	v_mul_lo_u32 v2, v2, 24                                    // 000000008090: D2850002 00013102
	s_waitcnt vmcnt(0)                                         // 000000008098: BF8C0F70
	v_lshl_add_u64 v[2:3], v[26:27], 0, v[2:3]                 // 00000000809C: D2080002 0409011A
	global_load_dwordx2 v[26:27], v[2:3], off sc0 sc1          // 0000000080A4: DE558000 1A7F0002
	s_waitcnt vmcnt(0)                                         // 0000000080AC: BF8C0F70
	global_atomic_cmpswap_x2 v[2:3], v12, v[26:29], s[30:31] offset:24 sc0 sc1// 0000000080B0: DF858018 021E1A0C
	s_waitcnt vmcnt(0)                                         // 0000000080B8: BF8C0F70
	buffer_inv sc0 sc1                                         // 0000000080BC: E0A4C000 00000000
	v_cmp_ne_u64_e32 vcc, v[2:3], v[28:29]                     // 0000000080C4: 7DDA3902
	s_and_saveexec_b64 s[34:35], vcc                           // 0000000080C8: BEA2206A
	s_cbranch_execz 30                                         // 0000000080CC: BF88001E <__ockl_dm_alloc+0x1848>
	s_mov_b64 s[36:37], 0                                      // 0000000080D0: BEA40180
	s_sleep 1                                                  // 0000000080D4: BF8E0001
	global_load_dwordx2 v[26:27], v12, s[30:31] offset:40      // 0000000080D8: DC548028 1A1E000C
	global_load_dwordx2 v[96:97], v12, s[30:31]                // 0000000080E0: DC548000 601E000C
	v_mov_b64_e32 v[28:29], v[2:3]                             // 0000000080E8: 7E387102
	s_waitcnt vmcnt(1)                                         // 0000000080EC: BF8C0F71
	v_and_b32_e32 v2, v26, v28                                 // 0000000080F0: 2604391A
	s_waitcnt vmcnt(0)                                         // 0000000080F4: BF8C0F70
	v_mad_u64_u32 v[2:3], vcc, v2, 24, v[96:97]                // 0000000080F8: D1E86A02 05813102
	v_and_b32_e32 v13, v27, v29                                // 000000008100: 261A3B1B
	v_mov_b32_e32 v26, v3                                      // 000000008104: 7E340303
	v_mad_u64_u32 v[26:27], vcc, v13, 24, v[26:27]             // 000000008108: D1E86A1A 0469310D
	v_mov_b32_e32 v3, v26                                      // 000000008110: 7E06031A
	global_load_dwordx2 v[26:27], v[2:3], off sc0 sc1          // 000000008114: DE558000 1A7F0002
	s_waitcnt vmcnt(0)                                         // 00000000811C: BF8C0F70
	global_atomic_cmpswap_x2 v[2:3], v12, v[26:29], s[30:31] offset:24 sc0 sc1// 000000008120: DF858018 021E1A0C
	s_waitcnt vmcnt(0)                                         // 000000008128: BF8C0F70
	buffer_inv sc0 sc1                                         // 00000000812C: E0A4C000 00000000
	v_cmp_eq_u64_e32 vcc, v[2:3], v[28:29]                     // 000000008134: 7DD43902
	s_or_b64 s[36:37], vcc, s[36:37]                           // 000000008138: 87A4246A
	s_andn2_b64 exec, exec, s[36:37]                           // 00000000813C: 89FE247E
	s_cbranch_execnz 65508                                     // 000000008140: BF89FFE4 <__ockl_dm_alloc+0x17d4>
	s_or_b64 exec, exec, s[36:37]                              // 000000008144: 87FE247E
	s_or_b64 exec, exec, s[34:35]                              // 000000008148: 87FE227E
	s_or_b64 exec, exec, s[22:23]                              // 00000000814C: 87FE167E
	s_waitcnt lgkmcnt(0)                                       // 000000008150: BF8CC07F
	global_load_dwordx2 v[96:97], v12, s[30:31] offset:40      // 000000008154: DC548028 601E000C
	global_load_dwordx4 v[26:29], v12, s[30:31]                // 00000000815C: DC5C8000 1A1E000C
	v_readfirstlane_b32 s35, v3                                // 000000008164: 7E460503
	v_readfirstlane_b32 s34, v2                                // 000000008168: 7E440502
	s_mov_b64 s[22:23], exec                                   // 00000000816C: BE96017E
	s_waitcnt vmcnt(1)                                         // 000000008170: BF8C0F71
	v_readfirstlane_b32 vcc_lo, v96                            // 000000008174: 7ED40560
	v_readfirstlane_b32 vcc_hi, v97                            // 000000008178: 7ED60561
	s_and_b64 vcc, vcc, s[34:35]                               // 00000000817C: 86EA226A
	s_mul_i32 s20, vcc_hi, 24                                  // 000000008180: 9214986B
	s_mul_hi_u32 s36, vcc_lo, 24                               // 000000008184: 9624986A
	s_add_i32 s37, s36, s20                                    // 000000008188: 81251424
	s_mul_i32 s36, vcc_lo, 24                                  // 00000000818C: 9224986A
	s_waitcnt vmcnt(0)                                         // 000000008190: BF8C0F70
	v_lshl_add_u64 v[96:97], v[26:27], 0, s[36:37]             // 000000008194: D2080060 0091011A
	s_and_saveexec_b64 s[36:37], s[16:17]                      // 00000000819C: BEA42010
	s_cbranch_execz 3                                          // 0000000081A0: BF880003 <__ockl_dm_alloc+0x18b0>
	v_mov_b64_e32 v[2:3], s[22:23]                             // 0000000081A4: 7E047016
	global_store_dwordx4 v[96:97], v[2:5], off offset:8        // 0000000081A8: DC7C8008 007F0260
	s_or_b64 exec, exec, s[36:37]                              // 0000000081B0: 87FE247E
	s_lshl_b64 s[22:23], vcc, 12                               // 0000000081B4: 8E968C6A
	v_lshl_add_u64 v[2:3], v[28:29], 0, s[22:23]               // 0000000081B8: D2080002 0059011C
	s_mov_b32 s22, s21                                         // 0000000081C0: BE960015
	s_mov_b32 s23, s21                                         // 0000000081C4: BE970015
	s_mov_b32 s20, s21                                         // 0000000081C8: BE940015
	v_mov_b64_e32 v[116:117], s[22:23]                         // 0000000081CC: 7EE87016
	v_lshlrev_b32_e32 v98, 6, v102                             // 0000000081D0: 24C4CC86
	v_readfirstlane_b32 s36, v2                                // 0000000081D4: 7E480502
	v_readfirstlane_b32 s37, v3                                // 0000000081D8: 7E4A0503
	v_mov_b64_e32 v[114:115], s[20:21]                         // 0000000081DC: 7EE47014
	s_nop 3                                                    // 0000000081E0: BF800003
	global_store_dwordx4 v98, v[18:21], s[36:37]               // 0000000081E4: DC7C8000 00241262
	global_store_dwordx4 v98, v[114:117], s[36:37] offset:16   // 0000000081EC: DC7C8010 00247262
	global_store_dwordx4 v98, v[114:117], s[36:37] offset:32   // 0000000081F4: DC7C8020 00247262
	global_store_dwordx4 v98, v[114:117], s[36:37] offset:48   // 0000000081FC: DC7C8030 00247262
	s_and_saveexec_b64 s[22:23], s[16:17]                      // 000000008204: BE962010
	s_cbranch_execz 84                                         // 000000008208: BF880054 <__ockl_dm_alloc+0x1a5c>
	global_load_dwordx2 v[116:117], v12, s[30:31] offset:32 sc0 sc1// 00000000820C: DE558020 741E000C
	global_load_dwordx2 v[28:29], v12, s[30:31] offset:40      // 000000008214: DC548028 1C1E000C
	v_mov_b32_e32 v114, s34                                    // 00000000821C: 7EE40222
	v_mov_b32_e32 v115, s35                                    // 000000008220: 7EE60223
	s_waitcnt vmcnt(0)                                         // 000000008224: BF8C0F70
	v_and_b32_e32 v13, s34, v28                                // 000000008228: 261A3822
	v_and_b32_e32 v28, s35, v29                                // 00000000822C: 26383A23
	v_mul_lo_u32 v29, v28, 24                                  // 000000008230: D285001D 0001311C
	v_mul_hi_u32 v53, v13, 24                                  // 000000008238: D2860035 0001310D
	v_mul_lo_u32 v28, v13, 24                                  // 000000008240: D285001C 0001310D
	v_add_u32_e32 v29, v53, v29                                // 000000008248: 683A3B35
	v_lshl_add_u64 v[100:101], v[26:27], 0, v[28:29]           // 00000000824C: D2080064 0471011A
	global_store_dwordx2 v[100:101], v[116:117], off           // 000000008254: DC748000 007F7464
	buffer_wbl2 sc0 sc1                                        // 00000000825C: E0A0C000 00000000
	s_waitcnt vmcnt(0)                                         // 000000008264: BF8C0F70
	global_atomic_cmpswap_x2 v[28:29], v12, v[114:117], s[30:31] offset:32 sc0 sc1// 000000008268: DF858020 1C1E720C
	s_waitcnt vmcnt(0)                                         // 000000008270: BF8C0F70
	v_cmp_ne_u64_e32 vcc, v[28:29], v[116:117]                 // 000000008274: 7DDAE91C
	s_and_saveexec_b64 s[36:37], vcc                           // 000000008278: BEA4206A
	s_cbranch_execz 17                                         // 00000000827C: BF880011 <__ockl_dm_alloc+0x19c4>
	s_mov_b64 s[38:39], 0                                      // 000000008280: BEA60180
	s_sleep 1                                                  // 000000008284: BF8E0001
	global_store_dwordx2 v[100:101], v[28:29], off             // 000000008288: DC748000 007F1C64
	v_mov_b32_e32 v26, s34                                     // 000000008290: 7E340222
	v_mov_b32_e32 v27, s35                                     // 000000008294: 7E360223
	buffer_wbl2 sc0 sc1                                        // 000000008298: E0A0C000 00000000
	s_waitcnt vmcnt(0)                                         // 0000000082A0: BF8C0F70
	global_atomic_cmpswap_x2 v[26:27], v12, v[26:29], s[30:31] offset:32 sc0 sc1// 0000000082A4: DF858020 1A1E1A0C
	s_waitcnt vmcnt(0)                                         // 0000000082AC: BF8C0F70
	v_cmp_eq_u64_e32 vcc, v[26:27], v[28:29]                   // 0000000082B0: 7DD4391A
	s_or_b64 s[38:39], vcc, s[38:39]                           // 0000000082B4: 87A6266A
	v_mov_b64_e32 v[28:29], v[26:27]                           // 0000000082B8: 7E38711A
	s_andn2_b64 exec, exec, s[38:39]                           // 0000000082BC: 89FE267E
	s_cbranch_execnz 65520                                     // 0000000082C0: BF89FFF0 <__ockl_dm_alloc+0x1984>
	s_or_b64 exec, exec, s[36:37]                              // 0000000082C4: 87FE247E
	global_load_dwordx2 v[26:27], v12, s[30:31] offset:16      // 0000000082C8: DC548010 1A1E000C
	s_mov_b64 s[38:39], exec                                   // 0000000082D0: BEA6017E
	v_mbcnt_lo_u32_b32 v13, s38, 0                             // 0000000082D4: D28C000D 00010026
	v_mbcnt_hi_u32_b32 v13, s39, v13                           // 0000000082DC: D28D000D 00021A27
	v_cmp_eq_u32_e32 vcc, 0, v13                               // 0000000082E4: 7D941A80
	s_and_saveexec_b64 s[36:37], vcc                           // 0000000082E8: BEA4206A
	s_cbranch_execz 8                                          // 0000000082EC: BF880008 <__ockl_dm_alloc+0x1a10>
	s_bcnt1_i32_b64 s20, s[38:39]                              // 0000000082F0: BE940D26
	v_mov_b32_e32 v28, s20                                     // 0000000082F4: 7E380214
	v_mov_b32_e32 v29, v12                                     // 0000000082F8: 7E3A030C
	buffer_wbl2 sc0 sc1                                        // 0000000082FC: E0A0C000 00000000
	s_waitcnt vmcnt(0)                                         // 000000008304: BF8C0F70
	global_atomic_add_x2 v[26:27], v[28:29], off offset:8 sc1  // 000000008308: DF888008 007F1C1A
	s_or_b64 exec, exec, s[36:37]                              // 000000008310: 87FE247E
	s_waitcnt vmcnt(0)                                         // 000000008314: BF8C0F70
	global_load_dwordx2 v[28:29], v[26:27], off offset:16      // 000000008318: DC548010 1C7F001A
	s_waitcnt vmcnt(0)                                         // 000000008320: BF8C0F70
	v_cmp_eq_u64_e32 vcc, 0, v[28:29]                          // 000000008324: 7DD43880
	s_cbranch_vccnz 12                                         // 000000008328: BF87000C <__ockl_dm_alloc+0x1a5c>
	global_load_dword v26, v[26:27], off offset:24             // 00000000832C: DC508018 1A7F001A
	v_mov_b32_e32 v27, v12                                     // 000000008334: 7E36030C
	s_waitcnt vmcnt(0)                                         // 000000008338: BF8C0F70
	v_readfirstlane_b32 s20, v26                               // 00000000833C: 7E28051A
	s_and_b32 m0, s20, 0xffffff                                // 000000008340: 867CFF14 00FFFFFF
	buffer_wbl2 sc0 sc1                                        // 000000008348: E0A0C000 00000000
	global_store_dwordx2 v[28:29], v[26:27], off sc0 sc1       // 000000008350: DE758000 007F1A1C
	s_sendmsg sendmsg(MSG_INTERRUPT)                           // 000000008358: BF900001
	s_or_b64 exec, exec, s[22:23]                              // 00000000835C: 87FE167E
	v_mov_b32_e32 v99, v12                                     // 000000008360: 7EC6030C
	v_lshl_add_u64 v[2:3], v[2:3], 0, v[98:99]                 // 000000008364: D2080002 05890102
	v_mov_b32_e32 v13, 1                                       // 00000000836C: 7E1A0281
	s_and_saveexec_b64 s[22:23], s[16:17]                      // 000000008370: BE962010
	s_cbranch_execz 6                                          // 000000008374: BF880006 <__ockl_dm_alloc+0x1a90>
	global_load_dword v13, v[96:97], off offset:20 sc0 sc1     // 000000008378: DE518014 0D7F0060
	s_waitcnt vmcnt(0)                                         // 000000008380: BF8C0F70
	buffer_inv sc0 sc1                                         // 000000008384: E0A4C000 00000000
	v_and_b32_e32 v13, 1, v13                                  // 00000000838C: 261A1A81
	s_or_b64 exec, exec, s[22:23]                              // 000000008390: 87FE167E
	v_readfirstlane_b32 s20, v13                               // 000000008394: 7E28050D
	s_cmp_eq_u32 s20, 0                                        // 000000008398: BF068014
	s_cbranch_scc1 3                                           // 00000000839C: BF850003 <__ockl_dm_alloc+0x1aac>
	s_mov_b64 s[22:23], 0                                      // 0000000083A0: BE960180
	s_sleep 1                                                  // 0000000083A4: BF8E0001
	s_branch 1                                                 // 0000000083A8: BF820001 <__ockl_dm_alloc+0x1ab0>
	s_mov_b64 s[22:23], -1                                     // 0000000083AC: BE9601C1
	s_andn2_b64 vcc, exec, s[22:23]                            // 0000000083B0: 89EA167E
	s_cbranch_vccnz 65517                                      // 0000000083B4: BF87FFED <__ockl_dm_alloc+0x1a6c>
	global_load_dwordx2 v[2:3], v[2:3], off                    // 0000000083B8: DC548000 027F0002
	s_and_saveexec_b64 s[22:23], s[16:17]                      // 0000000083C0: BE962010
	s_cbranch_execz 54                                         // 0000000083C4: BF880036 <__ockl_dm_alloc+0x1ba0>
	global_load_dwordx2 v[26:27], v12, s[30:31] offset:40      // 0000000083C8: DC548028 1A1E000C
	global_load_dwordx2 v[100:101], v12, s[30:31] offset:24 sc0 sc1// 0000000083D0: DE558018 641E000C
	global_load_dwordx2 v[28:29], v12, s[30:31]                // 0000000083D8: DC548000 1C1E000C
	s_waitcnt vmcnt(2)                                         // 0000000083E0: BF8C0F72
	v_readfirstlane_b32 vcc_lo, v26                            // 0000000083E4: 7ED4051A
	v_readfirstlane_b32 vcc_hi, v27                            // 0000000083E8: 7ED6051B
	s_add_u32 s20, vcc_lo, 1                                   // 0000000083EC: 8014816A
	s_addc_u32 s36, vcc_hi, 0                                  // 0000000083F0: 8224806B
	s_add_u32 s16, s20, s34                                    // 0000000083F4: 80102214
	s_addc_u32 s17, s36, s35                                   // 0000000083F8: 82112324
	s_cmp_eq_u64 s[16:17], 0                                   // 0000000083FC: BF128010
	s_cselect_b32 s17, s36, s17                                // 000000008400: 85111124
	s_cselect_b32 s16, s20, s16                                // 000000008404: 85101014
	s_and_b64 vcc, s[16:17], vcc                               // 000000008408: 86EA6A10
	s_mul_i32 s20, vcc_hi, 24                                  // 00000000840C: 9214986B
	s_mul_hi_u32 vcc_hi, vcc_lo, 24                            // 000000008410: 966B986A
	s_mul_i32 vcc_lo, vcc_lo, 24                               // 000000008414: 926A986A
	s_add_i32 vcc_hi, vcc_hi, s20                              // 000000008418: 816B146B
	s_waitcnt vmcnt(0)                                         // 00000000841C: BF8C0F70
	v_lshl_add_u64 v[96:97], v[28:29], 0, vcc                  // 000000008420: D2080060 01A9011C
	v_mov_b32_e32 v98, s16                                     // 000000008428: 7EC40210
	global_store_dwordx2 v[96:97], v[100:101], off             // 00000000842C: DC748000 007F6460
	v_mov_b32_e32 v99, s17                                     // 000000008434: 7EC60211
	buffer_wbl2 sc0 sc1                                        // 000000008438: E0A0C000 00000000
	s_waitcnt vmcnt(0)                                         // 000000008440: BF8C0F70
	global_atomic_cmpswap_x2 v[28:29], v12, v[98:101], s[30:31] offset:24 sc0 sc1// 000000008444: DF858018 1C1E620C
	s_waitcnt vmcnt(0)                                         // 00000000844C: BF8C0F70
	v_cmp_ne_u64_e32 vcc, v[28:29], v[100:101]                 // 000000008450: 7DDAC91C
	s_and_b64 exec, exec, vcc                                  // 000000008454: 86FE6A7E
	s_cbranch_execz 17                                         // 000000008458: BF880011 <__ockl_dm_alloc+0x1ba0>
	s_mov_b64 s[34:35], 0                                      // 00000000845C: BEA20180
	s_sleep 1                                                  // 000000008460: BF8E0001
	global_store_dwordx2 v[96:97], v[28:29], off               // 000000008464: DC748000 007F1C60
	v_mov_b32_e32 v26, s16                                     // 00000000846C: 7E340210
	v_mov_b32_e32 v27, s17                                     // 000000008470: 7E360211
	buffer_wbl2 sc0 sc1                                        // 000000008474: E0A0C000 00000000
	s_waitcnt vmcnt(0)                                         // 00000000847C: BF8C0F70
	global_atomic_cmpswap_x2 v[26:27], v12, v[26:29], s[30:31] offset:24 sc0 sc1// 000000008480: DF858018 1A1E1A0C
	s_waitcnt vmcnt(0)                                         // 000000008488: BF8C0F70
	v_cmp_eq_u64_e32 vcc, v[26:27], v[28:29]                   // 00000000848C: 7DD4391A
	s_or_b64 s[34:35], vcc, s[34:35]                           // 000000008490: 87A2226A
	v_mov_b64_e32 v[28:29], v[26:27]                           // 000000008494: 7E38711A
	s_andn2_b64 exec, exec, s[34:35]                           // 000000008498: 89FE227E
	s_cbranch_execnz 65520                                     // 00000000849C: BF89FFF0 <__ockl_dm_alloc+0x1b60>
	s_or_b64 exec, exec, s[22:23]                              // 0000000084A0: 87FE167E
	s_or_b64 exec, exec, s[94:95]                              // 0000000084A4: 87FE5E7E
	s_or_b64 exec, exec, s[18:19]                              // 0000000084A8: 87FE127E
	s_waitcnt vmcnt(0)                                         // 0000000084AC: BF8C0F70
	v_readfirstlane_b32 s18, v2                                // 0000000084B0: 7E240502
	v_readfirstlane_b32 s19, v3                                // 0000000084B4: 7E260503
	s_cmp_eq_u64 s[18:19], 0                                   // 0000000084B8: BF128012
	s_cbranch_scc1 490                                         // 0000000084BC: BF8501EA <__ockl_dm_alloc+0x2368>
	global_load_dword v10, v[68:69], off offset:56             // 0000000084C0: DC508038 0A7F0044
	v_mbcnt_lo_u32_b32 v2, exec_lo, 0                          // 0000000084C8: D28C0002 0001007E
	v_mbcnt_hi_u32_b32 v13, exec_hi, v2                        // 0000000084D0: D28D000D 0002047F
	s_bcnt1_i32_b64 s30, exec                                  // 0000000084D8: BE9E0D7E
	s_waitcnt vmcnt(0)                                         // 0000000084DC: BF8C0F70
	v_add_u32_e32 v2, 31, v10                                  // 0000000084E0: 6804149F
	v_lshrrev_b32_e32 v11, 5, v2                               // 0000000084E4: 20160485
	s_and_saveexec_b64 s[16:17], s[10:11]                      // 0000000084E8: BE90200A
	s_xor_b64 s[16:17], exec, s[16:17]                         // 0000000084EC: 8890107E
	s_cbranch_execz 48                                         // 0000000084F0: BF880030 <__ockl_dm_alloc+0x1cb4>
	global_load_dword v26, v[68:69], off offset:76             // 0000000084F4: DC50804C 1A7F0044
	v_cmp_lt_u32_e32 vcc, v13, v11                             // 0000000084FC: 7D92170D
	s_and_saveexec_b64 s[22:23], vcc                           // 000000008500: BE96206A
	s_cbranch_execz 18                                         // 000000008504: BF880012 <__ockl_dm_alloc+0x1c50>
	v_lshlrev_b32_e32 v2, 2, v13                               // 000000008508: 24041A82
	v_mov_b32_e32 v3, v12                                      // 00000000850C: 7E06030C
	v_lshl_add_u64 v[2:3], s[18:19], 0, v[2:3]                 // 000000008510: D2080002 04090012
	v_lshl_add_u64 v[2:3], v[2:3], 0, 16                       // 000000008518: D2080002 02410102
	s_lshl_b32 s20, s30, 2                                     // 000000008520: 8E14821E
	s_mov_b64 s[94:95], 0                                      // 000000008524: BEDE0180
	v_mov_b32_e32 v27, v13                                     // 000000008528: 7E36030D
	v_add_u32_e32 v27, s30, v27                                // 00000000852C: 6836361E
	v_cmp_ge_u32_e32 vcc, v27, v11                             // 000000008530: 7D9C171B
	global_store_dword v[2:3], v12, off                        // 000000008534: DC708000 007F0C02
	s_or_b64 s[94:95], vcc, s[94:95]                           // 00000000853C: 87DE5E6A
	v_lshl_add_u64 v[2:3], v[2:3], 0, s[20:21]                 // 000000008540: D2080002 00510102
	s_andn2_b64 exec, exec, s[94:95]                           // 000000008548: 89FE5E7E
	s_cbranch_execnz 65527                                     // 00000000854C: BF89FFF7 <__ockl_dm_alloc+0x1c2c>
	s_or_b64 exec, exec, s[22:23]                              // 000000008550: 87FE167E
	global_load_dword v2, v[68:69], off offset:72              // 000000008554: DC508048 027F0044
	s_waitcnt vmcnt(0)                                         // 00000000855C: BF8C0F70
	v_mad_u64_u32 v[2:3], s[22:23], v26, v13, v[2:3]           // 000000008560: D1E81602 040A1B1A
	v_cmp_lt_u32_e32 vcc, v2, v10                              // 000000008568: 7D921502
	s_and_saveexec_b64 s[22:23], vcc                           // 00000000856C: BE96206A
	s_cbranch_execz 15                                         // 000000008570: BF88000F <__ockl_dm_alloc+0x1cb0>
	v_mul_lo_u32 v3, v26, s30                                  // 000000008574: D2850003 00003D1A
	s_mov_b64 s[94:95], 0                                      // 00000000857C: BEDE0180
	v_lshlrev_b32_e64 v26, v2, 1                               // 000000008580: D112001A 00010302
	v_lshrrev_b32_e32 v27, 3, v2                               // 000000008588: 20360483
	v_add_u32_e32 v2, v2, v3                                   // 00000000858C: 68040702
	v_cmp_ge_u32_e32 vcc, v2, v10                              // 000000008590: 7D9C1502
	v_and_b32_e32 v27, 0x1ffffffc, v27                         // 000000008594: 263636FF 1FFFFFFC
	s_or_b64 s[94:95], vcc, s[94:95]                           // 00000000859C: 87DE5E6A
	global_store_dword v27, v26, s[18:19] offset:16            // 0000000085A0: DC708010 00121A1B
	s_andn2_b64 exec, exec, s[94:95]                           // 0000000085A8: 89FE5E7E
	s_cbranch_execnz 65524                                     // 0000000085AC: BF89FFF4 <__ockl_dm_alloc+0x1c80>
	s_or_b64 exec, exec, s[22:23]                              // 0000000085B0: 87FE167E
	s_andn2_saveexec_b64 s[16:17], s[16:17]                    // 0000000085B4: BE902310
	s_cbranch_execz 25                                         // 0000000085B8: BF880019 <__ockl_dm_alloc+0x1d20>
	v_cmp_lt_u32_e32 vcc, v13, v11                             // 0000000085BC: 7D92170D
	s_and_saveexec_b64 s[22:23], vcc                           // 0000000085C0: BE96206A
	s_cbranch_execz 21                                         // 0000000085C4: BF880015 <__ockl_dm_alloc+0x1d1c>
	global_load_dword v26, v[68:69], off offset:80             // 0000000085C8: DC508050 1A7F0044
	v_lshlrev_b32_e32 v2, 2, v13                               // 0000000085D0: 24041A82
	v_mov_b32_e32 v3, v12                                      // 0000000085D4: 7E06030C
	v_lshl_add_u64 v[2:3], s[18:19], 0, v[2:3]                 // 0000000085D8: D2080002 04090012
	v_lshl_add_u64 v[2:3], v[2:3], 0, 16                       // 0000000085E0: D2080002 02410102
	s_lshl_b32 s20, s30, 2                                     // 0000000085E8: 8E14821E
	s_mov_b64 s[94:95], 0                                      // 0000000085EC: BEDE0180
	v_mov_b32_e32 v27, v13                                     // 0000000085F0: 7E36030D
	s_waitcnt vmcnt(0)                                         // 0000000085F4: BF8C0F70
	v_add_u32_e32 v27, s30, v27                                // 0000000085F8: 6836361E
	v_cmp_ge_u32_e32 vcc, v27, v11                             // 0000000085FC: 7D9C171B
	global_store_dword v[2:3], v26, off                        // 000000008600: DC708000 007F1A02
	s_or_b64 s[94:95], vcc, s[94:95]                           // 000000008608: 87DE5E6A
	v_lshl_add_u64 v[2:3], v[2:3], 0, s[20:21]                 // 00000000860C: D2080002 00510102
	s_andn2_b64 exec, exec, s[94:95]                           // 000000008614: 89FE5E7E
	s_cbranch_execnz 65527                                     // 000000008618: BF89FFF7 <__ockl_dm_alloc+0x1cf8>
	s_or_b64 exec, exec, s[22:23]                              // 00000000861C: 87FE167E
	s_or_b64 exec, exec, s[16:17]                              // 000000008620: 87FE107E
	v_cmp_eq_u32_e32 vcc, 0, v13                               // 000000008624: 7D941A80
	s_and_saveexec_b64 s[16:17], vcc                           // 000000008628: BE90206A
	s_cbranch_execz 16                                         // 00000000862C: BF880010 <__ockl_dm_alloc+0x1d70>
	s_and_saveexec_b64 s[22:23], s[12:13]                      // 000000008630: BE96200C
	s_cbranch_execz 11                                         // 000000008634: BF88000B <__ockl_dm_alloc+0x1d64>
	v_add_u32_e32 v2, -1, v11                                  // 000000008638: 680416C1
	v_mov_b32_e32 v3, v12                                      // 00000000863C: 7E06030C
	v_lshl_add_u64 v[2:3], v[2:3], 2, s[18:19]                 // 000000008640: D2080002 00490502
	global_load_dword v11, v[2:3], off offset:16               // 000000008648: DC508010 0B7F0002
	s_waitcnt vmcnt(0)                                         // 000000008650: BF8C0F70
	v_lshl_or_b32 v10, -1, v10, v11                            // 000000008654: D200000A 042E14C1
	global_store_dword v[2:3], v10, off offset:16              // 00000000865C: DC708010 007F0A02
	s_or_b64 exec, exec, s[22:23]                              // 000000008664: 87FE167E
	global_store_dwordx4 v12, v[22:25], s[18:19]               // 000000008668: DC7C8000 0012160C
	s_or_b64 exec, exec, s[16:17]                              // 000000008670: 87FE107E
	v_mov_b32_e32 v2, s67                                      // 000000008674: 7E040243
	s_and_saveexec_b64 s[16:17], s[14:15]                      // 000000008678: BE90200E
	s_cbranch_execz 2                                          // 00000000867C: BF880002 <__ockl_dm_alloc+0x1d88>
	global_load_dword v2, v[66:67], off offset:2304 sc1        // 000000008680: DE508900 027F0042
	s_or_b64 exec, exec, s[16:17]                              // 000000008688: 87FE107E
	s_waitcnt vmcnt(0)                                         // 00000000868C: BF8C0F70
	v_readfirstlane_b32 s67, v2                                // 000000008690: 7E860502
	s_cmp_eq_u32 s67, 0x10100                                  // 000000008694: BF06FF43 00010100
	s_cbranch_scc1 63                                          // 00000000869C: BF85003F <__ockl_dm_alloc+0x1e9c>
	v_mov_b32_e32 v2, s68                                      // 0000000086A0: 7E040244
	s_and_saveexec_b64 s[16:17], s[14:15]                      // 0000000086A4: BE90200E
	s_cbranch_execz 2                                          // 0000000086A8: BF880002 <__ockl_dm_alloc+0x1db4>
	global_load_dword v2, v[80:81], off sc1                    // 0000000086AC: DE508000 027F0050
	s_or_b64 exec, exec, s[16:17]                              // 0000000086B4: 87FE107E
	s_waitcnt vmcnt(0)                                         // 0000000086B8: BF8C0F70
	v_readfirstlane_b32 s68, v2                                // 0000000086BC: 7E880502
	s_mov_b64 s[22:23], -1                                     // 0000000086C0: BE9601C1
	s_cmp_lg_u32 s67, s68                                      // 0000000086C4: BF074443
	s_mov_b64 s[94:95], -1                                     // 0000000086C8: BEDE01C1
	s_cbranch_scc0 49                                          // 0000000086CC: BF840031 <__ockl_dm_alloc+0x1e94>
	v_mov_b32_e32 v10, 0                                       // 0000000086D0: 7E140280
	v_mov_b32_e32 v11, 0                                       // 0000000086D4: 7E160280
	s_and_saveexec_b64 s[16:17], s[14:15]                      // 0000000086D8: BE90200E
	s_cbranch_execz 37                                         // 0000000086DC: BF880025 <__ockl_dm_alloc+0x1e74>
	s_cmpk_lt_u32 s67, 0x100                                   // 0000000086E0: B6430100
	s_mov_b32 s20, s67                                         // 0000000086E4: BE940043
	v_mov_b64_e32 v[2:3], v[70:71]                             // 0000000086E8: 7E047146
	s_cbranch_scc1 9                                           // 0000000086EC: BF850009 <__ockl_dm_alloc+0x1e14>
	s_add_i32 s20, s67, 0xffffff00                             // 0000000086F0: 8114FF43 FFFFFF00
	s_lshr_b32 s20, s20, 8                                     // 0000000086F8: 8F148814
	v_mad_u64_u32 v[2:3], s[22:23], s20, 24, v[70:71]          // 0000000086FC: D1E81602 05193014
	global_load_dwordx2 v[2:3], v[2:3], off sc1                // 000000008704: DE548000 027F0002
	s_and_b32 s20, s67, 0xff                                   // 00000000870C: 8614FF43 000000FF
	v_mov_b32_e32 v10, s67                                     // 000000008714: 7E140243
	s_waitcnt vmcnt(0)                                         // 000000008718: BF8C0F70
	v_mad_u64_u32 v[2:3], s[22:23], s20, 24, v[2:3]            // 00000000871C: D1E81602 04093014
	global_store_dword v12, v10, s[18:19] offset:4             // 000000008724: DC708004 00120A0C
	v_mov_b32_e32 v10, s18                                     // 00000000872C: 7E140212
	v_mov_b32_e32 v11, s19                                     // 000000008730: 7E160213
	v_mov_b32_e32 v13, v12                                     // 000000008734: 7E1A030C
	global_atomic_cmpswap_x2 v[26:27], v[2:3], v[10:13], off offset:8 sc0// 000000008738: DD858008 1A7F0A02
	s_waitcnt vmcnt(0)                                         // 000000008740: BF8C0F70
	v_cmp_eq_u64_e32 vcc, 0, v[26:27]                          // 000000008744: 7DD43480
	v_mov_b32_e32 v10, 0                                       // 000000008748: 7E140280
	v_mov_b32_e32 v11, 0                                       // 00000000874C: 7E160280
	s_and_saveexec_b64 s[22:23], vcc                           // 000000008750: BE96206A
	s_cbranch_execz 6                                          // 000000008754: BF880006 <__ockl_dm_alloc+0x1e70>
	buffer_wbl2 sc1                                            // 000000008758: E0A08000 00000000
	global_atomic_add v[66:67], v5, off offset:2304            // 000000008760: DD088900 007F0542
	v_mov_b32_e32 v10, v3                                      // 000000008768: 7E140303
	v_mov_b32_e32 v11, v2                                      // 00000000876C: 7E160302
	s_or_b64 exec, exec, s[22:23]                              // 000000008770: 87FE167E
	s_or_b64 exec, exec, s[16:17]                              // 000000008774: 87FE107E
	v_readfirstlane_b32 s16, v11                               // 000000008778: 7E20050B
	v_readfirstlane_b32 s17, v10                               // 00000000877C: 7E22050A
	s_cmp_lg_u64 s[16:17], 0                                   // 000000008780: BF138010
	s_cbranch_scc1 2                                           // 000000008784: BF850002 <__ockl_dm_alloc+0x1e90>
	s_mov_b64 s[94:95], 0                                      // 000000008788: BEDE0180
	s_sleep 2                                                  // 00000000878C: BF8E0002
	s_mov_b64 s[22:23], 0                                      // 000000008790: BE960180
	s_mov_b64 s[30:31], 0                                      // 000000008794: BE9E0180
	s_branch 3                                                 // 000000008798: BF820003 <__ockl_dm_alloc+0x1ea8>
	s_mov_b64 s[30:31], -1                                     // 00000000879C: BE9E01C1
	s_mov_b64 s[22:23], 0                                      // 0000000087A0: BE960180
	s_mov_b64 s[94:95], -1                                     // 0000000087A4: BEDE01C1
	s_and_b64 vcc, exec, s[94:95]                              // 0000000087A8: 86EA5E7E
	s_cbranch_vccz 65457                                       // 0000000087AC: BF86FFB1 <__ockl_dm_alloc+0x1d74>
	s_and_b64 vcc, exec, s[30:31]                              // 0000000087B0: 86EA1E7E
	s_cbranch_vccnz 302                                        // 0000000087B4: BF87012E <__ockl_dm_alloc+0x2370>
	s_xor_b64 s[22:23], s[22:23], -1                           // 0000000087B8: 8896C116
	s_mov_b64 s[94:95], -1                                     // 0000000087BC: BEDE01C1
	s_and_b64 vcc, exec, s[22:23]                              // 0000000087C0: 86EA167E
	s_cbranch_vccz 1                                           // 0000000087C4: BF860001 <__ockl_dm_alloc+0x1ecc>
	s_mov_b64 s[94:95], 0                                      // 0000000087C8: BEDE0180
	s_mov_b64 s[22:23], 0                                      // 0000000087CC: BE960180
	s_andn2_b64 vcc, exec, s[94:95]                            // 0000000087D0: 89EA5E7E
	v_mov_b64_e32 v[10:11], s[16:17]                           // 0000000087D4: 7E147010
	s_cbranch_vccnz 64998                                      // 0000000087D8: BF87FDE6 <__ockl_dm_alloc+0x1674>
	s_and_saveexec_b64 s[94:95], s[14:15]                      // 0000000087DC: BEDE200E
	s_cbranch_execz 285                                        // 0000000087E0: BF88011D <__ockl_dm_alloc+0x2358>
	s_load_dwordx2 s[30:31], s[8:9], 0x50                      // 0000000087E4: C0060784 00000050
	v_readfirstlane_b32 s16, v102                              // 0000000087EC: 7E200566
	v_mov_b64_e32 v[2:3], 0                                    // 0000000087F0: 7E047080
	s_nop 0                                                    // 0000000087F4: BF800000
	v_cmp_eq_u32_e64 s[16:17], s16, v102                       // 0000000087F8: D0CA0010 0002CC10
	s_and_saveexec_b64 s[22:23], s[16:17]                      // 000000008800: BE962010
	s_cbranch_execz 65                                         // 000000008804: BF880041 <__ockl_dm_alloc+0x200c>
	s_waitcnt lgkmcnt(0)                                       // 000000008808: BF8CC07F
	global_load_dwordx2 v[28:29], v12, s[30:31] offset:24 sc0 sc1// 00000000880C: DE558018 1C1E000C
	s_waitcnt vmcnt(0)                                         // 000000008814: BF8C0F70
	buffer_inv sc0 sc1                                         // 000000008818: E0A4C000 00000000
	global_load_dwordx2 v[2:3], v12, s[30:31] offset:40        // 000000008820: DC548028 021E000C
	global_load_dwordx2 v[10:11], v12, s[30:31]                // 000000008828: DC548000 0A1E000C
	s_waitcnt vmcnt(1)                                         // 000000008830: BF8C0F71
	v_and_b32_e32 v2, v2, v28                                  // 000000008834: 26043902
	v_and_b32_e32 v3, v3, v29                                  // 000000008838: 26063B03
	v_mul_lo_u32 v3, v3, 24                                    // 00000000883C: D2850003 00013103
	v_mul_hi_u32 v13, v2, 24                                   // 000000008844: D286000D 00013102
	v_add_u32_e32 v3, v13, v3                                  // 00000000884C: 6806070D
	v_mul_lo_u32 v2, v2, 24                                    // 000000008850: D2850002 00013102
	s_waitcnt vmcnt(0)                                         // 000000008858: BF8C0F70
	v_lshl_add_u64 v[2:3], v[10:11], 0, v[2:3]                 // 00000000885C: D2080002 0409010A
	global_load_dwordx2 v[26:27], v[2:3], off sc0 sc1          // 000000008864: DE558000 1A7F0002
	s_waitcnt vmcnt(0)                                         // 00000000886C: BF8C0F70
	global_atomic_cmpswap_x2 v[2:3], v12, v[26:29], s[30:31] offset:24 sc0 sc1// 000000008870: DF858018 021E1A0C
	s_waitcnt vmcnt(0)                                         // 000000008878: BF8C0F70
	buffer_inv sc0 sc1                                         // 00000000887C: E0A4C000 00000000
	v_cmp_ne_u64_e32 vcc, v[2:3], v[28:29]                     // 000000008884: 7DDA3902
	s_and_saveexec_b64 s[34:35], vcc                           // 000000008888: BEA2206A
	s_cbranch_execz 30                                         // 00000000888C: BF88001E <__ockl_dm_alloc+0x2008>
	s_mov_b64 s[36:37], 0                                      // 000000008890: BEA40180
	s_sleep 1                                                  // 000000008894: BF8E0001
	global_load_dwordx2 v[10:11], v12, s[30:31] offset:40      // 000000008898: DC548028 0A1E000C
	global_load_dwordx2 v[26:27], v12, s[30:31]                // 0000000088A0: DC548000 1A1E000C
	v_mov_b64_e32 v[28:29], v[2:3]                             // 0000000088A8: 7E387102
	s_waitcnt vmcnt(1)                                         // 0000000088AC: BF8C0F71
	v_and_b32_e32 v2, v10, v28                                 // 0000000088B0: 2604390A
	s_waitcnt vmcnt(0)                                         // 0000000088B4: BF8C0F70
	v_mad_u64_u32 v[2:3], vcc, v2, 24, v[26:27]                // 0000000088B8: D1E86A02 04693102
	v_and_b32_e32 v11, v11, v29                                // 0000000088C0: 26163B0B
	v_mov_b32_e32 v10, v3                                      // 0000000088C4: 7E140303
	v_mad_u64_u32 v[10:11], vcc, v11, 24, v[10:11]             // 0000000088C8: D1E86A0A 0429310B
	v_mov_b32_e32 v3, v10                                      // 0000000088D0: 7E06030A
	global_load_dwordx2 v[26:27], v[2:3], off sc0 sc1          // 0000000088D4: DE558000 1A7F0002
	s_waitcnt vmcnt(0)                                         // 0000000088DC: BF8C0F70
	global_atomic_cmpswap_x2 v[2:3], v12, v[26:29], s[30:31] offset:24 sc0 sc1// 0000000088E0: DF858018 021E1A0C
	s_waitcnt vmcnt(0)                                         // 0000000088E8: BF8C0F70
	buffer_inv sc0 sc1                                         // 0000000088EC: E0A4C000 00000000
	v_cmp_eq_u64_e32 vcc, v[2:3], v[28:29]                     // 0000000088F4: 7DD43902
	s_or_b64 s[36:37], vcc, s[36:37]                           // 0000000088F8: 87A4246A
	s_andn2_b64 exec, exec, s[36:37]                           // 0000000088FC: 89FE247E
	s_cbranch_execnz 65508                                     // 000000008900: BF89FFE4 <__ockl_dm_alloc+0x1f94>
	s_or_b64 exec, exec, s[36:37]                              // 000000008904: 87FE247E
	s_or_b64 exec, exec, s[34:35]                              // 000000008908: 87FE227E
	s_or_b64 exec, exec, s[22:23]                              // 00000000890C: 87FE167E
	s_waitcnt lgkmcnt(0)                                       // 000000008910: BF8CC07F
	global_load_dwordx2 v[10:11], v12, s[30:31] offset:40      // 000000008914: DC548028 0A1E000C
	global_load_dwordx4 v[26:29], v12, s[30:31]                // 00000000891C: DC5C8000 1A1E000C
	v_readfirstlane_b32 s35, v3                                // 000000008924: 7E460503
	v_readfirstlane_b32 s34, v2                                // 000000008928: 7E440502
	s_mov_b64 s[22:23], exec                                   // 00000000892C: BE96017E
	s_waitcnt vmcnt(1)                                         // 000000008930: BF8C0F71
	v_readfirstlane_b32 vcc_lo, v10                            // 000000008934: 7ED4050A
	v_readfirstlane_b32 vcc_hi, v11                            // 000000008938: 7ED6050B
	s_and_b64 vcc, vcc, s[34:35]                               // 00000000893C: 86EA226A
	s_mul_i32 s20, vcc_hi, 24                                  // 000000008940: 9214986B
	s_mul_hi_u32 s36, vcc_lo, 24                               // 000000008944: 9624986A
	s_add_i32 s37, s36, s20                                    // 000000008948: 81251424
	s_mul_i32 s36, vcc_lo, 24                                  // 00000000894C: 9224986A
	s_waitcnt vmcnt(0)                                         // 000000008950: BF8C0F70
	v_lshl_add_u64 v[10:11], v[26:27], 0, s[36:37]             // 000000008954: D208000A 0091011A
	s_and_saveexec_b64 s[36:37], s[16:17]                      // 00000000895C: BEA42010
	s_cbranch_execz 3                                          // 000000008960: BF880003 <__ockl_dm_alloc+0x2070>
	v_mov_b64_e32 v[2:3], s[22:23]                             // 000000008964: 7E047016
	global_store_dwordx4 v[10:11], v[2:5], off offset:8        // 000000008968: DC7C8008 007F020A
	s_or_b64 exec, exec, s[36:37]                              // 000000008970: 87FE247E
	s_lshl_b64 s[22:23], vcc, 12                               // 000000008974: 8E968C6A
	v_lshl_add_u64 v[2:3], v[28:29], 0, s[22:23]               // 000000008978: D2080002 0059011C
	s_mov_b32 s22, s21                                         // 000000008980: BE960015
	s_mov_b32 s23, s21                                         // 000000008984: BE970015
	s_mov_b32 s20, s21                                         // 000000008988: BE940015
	v_mov_b64_e32 v[98:99], s[22:23]                           // 00000000898C: 7EC47016
	v_lshlrev_b32_e32 v13, 6, v102                             // 000000008990: 241ACC86
	v_mov_b64_e32 v[28:29], s[18:19]                           // 000000008994: 7E387012
	v_readfirstlane_b32 s18, v2                                // 000000008998: 7E240502
	v_readfirstlane_b32 s19, v3                                // 00000000899C: 7E260503
	v_mov_b64_e32 v[96:97], s[20:21]                           // 0000000089A0: 7EC07014
	s_nop 3                                                    // 0000000089A4: BF800003
	global_store_dwordx2 v13, v[28:29], s[18:19]               // 0000000089A8: DC748000 00121C0D
	global_store_dwordx4 v13, v[96:99], s[18:19] offset:8      // 0000000089B0: DC7C8008 0012600D
	global_store_dwordx4 v13, v[96:99], s[18:19] offset:24     // 0000000089B8: DC7C8018 0012600D
	global_store_dwordx4 v13, v[96:99], s[18:19] offset:40     // 0000000089C0: DC7C8028 0012600D
	global_store_dwordx2 v13, v[54:55], s[18:19] offset:56     // 0000000089C8: DC748038 0012360D
	s_and_saveexec_b64 s[18:19], s[16:17]                      // 0000000089D0: BE922010
	s_cbranch_execz 84                                         // 0000000089D4: BF880054 <__ockl_dm_alloc+0x2228>
	global_load_dwordx2 v[98:99], v12, s[30:31] offset:32 sc0 sc1// 0000000089D8: DE558020 621E000C
	global_load_dwordx2 v[2:3], v12, s[30:31] offset:40        // 0000000089E0: DC548028 021E000C
	v_mov_b32_e32 v96, s34                                     // 0000000089E8: 7EC00222
	v_mov_b32_e32 v97, s35                                     // 0000000089EC: 7EC20223
	s_waitcnt vmcnt(0)                                         // 0000000089F0: BF8C0F70
	v_and_b32_e32 v2, s34, v2                                  // 0000000089F4: 26040422
	v_and_b32_e32 v3, s35, v3                                  // 0000000089F8: 26060623
	v_mul_lo_u32 v3, v3, 24                                    // 0000000089FC: D2850003 00013103
	v_mul_hi_u32 v13, v2, 24                                   // 000000008A04: D286000D 00013102
	v_mul_lo_u32 v2, v2, 24                                    // 000000008A0C: D2850002 00013102
	v_add_u32_e32 v3, v13, v3                                  // 000000008A14: 6806070D
	v_lshl_add_u64 v[2:3], v[26:27], 0, v[2:3]                 // 000000008A18: D2080002 0409011A
	global_store_dwordx2 v[2:3], v[98:99], off                 // 000000008A20: DC748000 007F6202
	buffer_wbl2 sc0 sc1                                        // 000000008A28: E0A0C000 00000000
	s_waitcnt vmcnt(0)                                         // 000000008A30: BF8C0F70
	global_atomic_cmpswap_x2 v[28:29], v12, v[96:99], s[30:31] offset:32 sc0 sc1// 000000008A34: DF858020 1C1E600C
	s_waitcnt vmcnt(0)                                         // 000000008A3C: BF8C0F70
	v_cmp_ne_u64_e32 vcc, v[28:29], v[98:99]                   // 000000008A40: 7DDAC51C
	s_and_saveexec_b64 s[22:23], vcc                           // 000000008A44: BE96206A
	s_cbranch_execz 17                                         // 000000008A48: BF880011 <__ockl_dm_alloc+0x2190>
	s_mov_b64 s[36:37], 0                                      // 000000008A4C: BEA40180
	s_sleep 1                                                  // 000000008A50: BF8E0001
	global_store_dwordx2 v[2:3], v[28:29], off                 // 000000008A54: DC748000 007F1C02
	v_mov_b32_e32 v26, s34                                     // 000000008A5C: 7E340222
	v_mov_b32_e32 v27, s35                                     // 000000008A60: 7E360223
	buffer_wbl2 sc0 sc1                                        // 000000008A64: E0A0C000 00000000
	s_waitcnt vmcnt(0)                                         // 000000008A6C: BF8C0F70
	global_atomic_cmpswap_x2 v[26:27], v12, v[26:29], s[30:31] offset:32 sc0 sc1// 000000008A70: DF858020 1A1E1A0C
	s_waitcnt vmcnt(0)                                         // 000000008A78: BF8C0F70
	v_cmp_eq_u64_e32 vcc, v[26:27], v[28:29]                   // 000000008A7C: 7DD4391A
	s_or_b64 s[36:37], vcc, s[36:37]                           // 000000008A80: 87A4246A
	v_mov_b64_e32 v[28:29], v[26:27]                           // 000000008A84: 7E38711A
	s_andn2_b64 exec, exec, s[36:37]                           // 000000008A88: 89FE247E
	s_cbranch_execnz 65520                                     // 000000008A8C: BF89FFF0 <__ockl_dm_alloc+0x2150>
	s_or_b64 exec, exec, s[22:23]                              // 000000008A90: 87FE167E
	global_load_dwordx2 v[2:3], v12, s[30:31] offset:16        // 000000008A94: DC548010 021E000C
	s_mov_b64 s[36:37], exec                                   // 000000008A9C: BEA4017E
	v_mbcnt_lo_u32_b32 v13, s36, 0                             // 000000008AA0: D28C000D 00010024
	v_mbcnt_hi_u32_b32 v13, s37, v13                           // 000000008AA8: D28D000D 00021A25
	v_cmp_eq_u32_e32 vcc, 0, v13                               // 000000008AB0: 7D941A80
	s_and_saveexec_b64 s[22:23], vcc                           // 000000008AB4: BE96206A
	s_cbranch_execz 8                                          // 000000008AB8: BF880008 <__ockl_dm_alloc+0x21dc>
	s_bcnt1_i32_b64 s20, s[36:37]                              // 000000008ABC: BE940D24
	v_mov_b32_e32 v26, s20                                     // 000000008AC0: 7E340214
	v_mov_b32_e32 v27, v12                                     // 000000008AC4: 7E36030C
	buffer_wbl2 sc0 sc1                                        // 000000008AC8: E0A0C000 00000000
	s_waitcnt vmcnt(0)                                         // 000000008AD0: BF8C0F70
	global_atomic_add_x2 v[2:3], v[26:27], off offset:8 sc1    // 000000008AD4: DF888008 007F1A02
	s_or_b64 exec, exec, s[22:23]                              // 000000008ADC: 87FE167E
	s_waitcnt vmcnt(0)                                         // 000000008AE0: BF8C0F70
	global_load_dwordx2 v[26:27], v[2:3], off offset:16        // 000000008AE4: DC548010 1A7F0002
	s_waitcnt vmcnt(0)                                         // 000000008AEC: BF8C0F70
	v_cmp_eq_u64_e32 vcc, 0, v[26:27]                          // 000000008AF0: 7DD43480
	s_cbranch_vccnz 12                                         // 000000008AF4: BF87000C <__ockl_dm_alloc+0x2228>
	global_load_dword v2, v[2:3], off offset:24                // 000000008AF8: DC508018 027F0002
	v_mov_b32_e32 v3, v12                                      // 000000008B00: 7E06030C
	s_waitcnt vmcnt(0)                                         // 000000008B04: BF8C0F70
	v_readfirstlane_b32 s20, v2                                // 000000008B08: 7E280502
	s_and_b32 m0, s20, 0xffffff                                // 000000008B0C: 867CFF14 00FFFFFF
	buffer_wbl2 sc0 sc1                                        // 000000008B14: E0A0C000 00000000
	global_store_dwordx2 v[26:27], v[2:3], off sc0 sc1         // 000000008B1C: DE758000 007F021A
	s_sendmsg sendmsg(MSG_INTERRUPT)                           // 000000008B24: BF900001
	s_or_b64 exec, exec, s[18:19]                              // 000000008B28: 87FE127E
	v_mov_b32_e32 v2, 1                                        // 000000008B2C: 7E040281
	s_and_saveexec_b64 s[18:19], s[16:17]                      // 000000008B30: BE922010
	s_cbranch_execz 6                                          // 000000008B34: BF880006 <__ockl_dm_alloc+0x2250>
	global_load_dword v2, v[10:11], off offset:20 sc0 sc1      // 000000008B38: DE518014 027F000A
	s_waitcnt vmcnt(0)                                         // 000000008B40: BF8C0F70
	buffer_inv sc0 sc1                                         // 000000008B44: E0A4C000 00000000
	v_and_b32_e32 v2, 1, v2                                    // 000000008B4C: 26040481
	s_or_b64 exec, exec, s[18:19]                              // 000000008B50: 87FE127E
	v_readfirstlane_b32 s18, v2                                // 000000008B54: 7E240502
	s_cmp_eq_u32 s18, 0                                        // 000000008B58: BF068012
	s_cbranch_scc1 3                                           // 000000008B5C: BF850003 <__ockl_dm_alloc+0x226c>
	s_mov_b64 s[18:19], 0                                      // 000000008B60: BE920180
	s_sleep 1                                                  // 000000008B64: BF8E0001
	s_branch 1                                                 // 000000008B68: BF820001 <__ockl_dm_alloc+0x2270>
	s_mov_b64 s[18:19], -1                                     // 000000008B6C: BE9201C1
	s_andn2_b64 vcc, exec, s[18:19]                            // 000000008B70: 89EA127E
	s_cbranch_vccnz 65517                                      // 000000008B74: BF87FFED <__ockl_dm_alloc+0x222c>
	s_and_b64 exec, exec, s[16:17]                             // 000000008B78: 86FE107E
	s_cbranch_execz 54                                         // 000000008B7C: BF880036 <__ockl_dm_alloc+0x2358>
	global_load_dwordx2 v[2:3], v12, s[30:31] offset:40        // 000000008B80: DC548028 021E000C
	global_load_dwordx2 v[98:99], v12, s[30:31] offset:24 sc0 sc1// 000000008B88: DE558018 621E000C
	global_load_dwordx2 v[10:11], v12, s[30:31]                // 000000008B90: DC548000 0A1E000C
	s_waitcnt vmcnt(2)                                         // 000000008B98: BF8C0F72
	v_readfirstlane_b32 s18, v2                                // 000000008B9C: 7E240502
	v_readfirstlane_b32 s19, v3                                // 000000008BA0: 7E260503
	s_add_u32 s20, s18, 1                                      // 000000008BA4: 80148112
	s_addc_u32 s22, s19, 0                                     // 000000008BA8: 82168013
	s_add_u32 s16, s20, s34                                    // 000000008BAC: 80102214
	s_addc_u32 s17, s22, s35                                   // 000000008BB0: 82112316
	s_cmp_eq_u64 s[16:17], 0                                   // 000000008BB4: BF128010
	s_cselect_b32 s17, s22, s17                                // 000000008BB8: 85111116
	s_cselect_b32 s16, s20, s16                                // 000000008BBC: 85101014
	s_and_b64 s[18:19], s[16:17], s[18:19]                     // 000000008BC0: 86921210
	s_mul_i32 s19, s19, 24                                     // 000000008BC4: 92139813
	s_mul_hi_u32 s20, s18, 24                                  // 000000008BC8: 96149812
	s_mul_i32 s18, s18, 24                                     // 000000008BCC: 92129812
	s_add_i32 s19, s20, s19                                    // 000000008BD0: 81131314
	s_waitcnt vmcnt(0)                                         // 000000008BD4: BF8C0F70
	v_lshl_add_u64 v[2:3], v[10:11], 0, s[18:19]               // 000000008BD8: D2080002 0049010A
	v_mov_b32_e32 v96, s16                                     // 000000008BE0: 7EC00210
	global_store_dwordx2 v[2:3], v[98:99], off                 // 000000008BE4: DC748000 007F6202
	v_mov_b32_e32 v97, s17                                     // 000000008BEC: 7EC20211
	buffer_wbl2 sc0 sc1                                        // 000000008BF0: E0A0C000 00000000
	s_waitcnt vmcnt(0)                                         // 000000008BF8: BF8C0F70
	global_atomic_cmpswap_x2 v[28:29], v12, v[96:99], s[30:31] offset:24 sc0 sc1// 000000008BFC: DF858018 1C1E600C
	s_waitcnt vmcnt(0)                                         // 000000008C04: BF8C0F70
	v_cmp_ne_u64_e32 vcc, v[28:29], v[98:99]                   // 000000008C08: 7DDAC51C
	s_and_b64 exec, exec, vcc                                  // 000000008C0C: 86FE6A7E
	s_cbranch_execz 17                                         // 000000008C10: BF880011 <__ockl_dm_alloc+0x2358>
	s_mov_b64 s[18:19], 0                                      // 000000008C14: BE920180
	s_sleep 1                                                  // 000000008C18: BF8E0001
	global_store_dwordx2 v[2:3], v[28:29], off                 // 000000008C1C: DC748000 007F1C02
	v_mov_b32_e32 v26, s16                                     // 000000008C24: 7E340210
	v_mov_b32_e32 v27, s17                                     // 000000008C28: 7E360211
	buffer_wbl2 sc0 sc1                                        // 000000008C2C: E0A0C000 00000000
	s_waitcnt vmcnt(0)                                         // 000000008C34: BF8C0F70
	global_atomic_cmpswap_x2 v[10:11], v12, v[26:29], s[30:31] offset:24 sc0 sc1// 000000008C38: DF858018 0A1E1A0C
	s_waitcnt vmcnt(0)                                         // 000000008C40: BF8C0F70
	v_cmp_eq_u64_e32 vcc, v[10:11], v[28:29]                   // 000000008C44: 7DD4390A
	s_or_b64 s[18:19], vcc, s[18:19]                           // 000000008C48: 8792126A
	v_mov_b64_e32 v[28:29], v[10:11]                           // 000000008C4C: 7E38710A
	s_andn2_b64 exec, exec, s[18:19]                           // 000000008C50: 89FE127E
	s_cbranch_execnz 65520                                     // 000000008C54: BF89FFF0 <__ockl_dm_alloc+0x2318>
	s_or_b64 exec, exec, s[94:95]                              // 000000008C58: 87FE5E7E
	s_mov_b64 s[22:23], -1                                     // 000000008C5C: BE9601C1
	v_mov_b64_e32 v[10:11], v[86:87]                           // 000000008C60: 7E147156
	s_branch 64707                                             // 000000008C64: BF82FCC3 <__ockl_dm_alloc+0x1674>
	s_mov_b64 s[22:23], 0                                      // 000000008C68: BE960180
	s_branch 64705                                             // 000000008C6C: BF82FCC1 <__ockl_dm_alloc+0x1674>
	s_mov_b64 s[22:23], 0                                      // 000000008C70: BE960180
	v_mov_b64_e32 v[10:11], 0                                  // 000000008C74: 7E147080
	s_branch 64702                                             // 000000008C78: BF82FCBE <__ockl_dm_alloc+0x1674>
	s_branch 125                                               // 000000008C7C: BF82007D <__ockl_dm_alloc+0x2574>
	v_cmp_ne_u64_e64 s[14:15], 1, v[86:87]                     // 000000008C80: D0ED000E 0002AC81
	s_and_b64 vcc, exec, s[14:15]                              // 000000008C88: 86EA0E7E
	s_cbranch_vccz 2                                           // 000000008C8C: BF860002 <__ockl_dm_alloc+0x2398>
	v_mov_b64_e32 v[64:65], v[86:87]                           // 000000008C90: 7E807156
	s_branch 119                                               // 000000008C94: BF820077 <__ockl_dm_alloc+0x2574>
	v_mbcnt_lo_u32_b32 v2, exec_lo, 0                          // 000000008C98: D28C0002 0001007E
	v_mbcnt_hi_u32_b32 v2, exec_hi, v2                         // 000000008CA0: D28D0002 0002047F
	v_cmp_eq_u32_e32 vcc, 0, v2                                // 000000008CA8: 7D940480
	s_and_saveexec_b64 s[16:17], vcc                           // 000000008CAC: BE90206A
	s_cbranch_execz 103                                        // 000000008CB0: BF880067 <__ockl_dm_alloc+0x2550>
	global_load_dwordx2 v[2:3], v[84:85], off sc1              // 000000008CB4: DE548000 027F0054
	s_memrealtime s[18:19]                                     // 000000008CBC: C0940480 00000000
	s_waitcnt lgkmcnt(0)                                       // 000000008CC4: BF8CC07F
	v_mov_b32_e32 v10, s19                                     // 000000008CC8: 7E140213
	s_waitcnt vmcnt(0)                                         // 000000008CCC: BF8C0F70
	v_sub_co_u32_e32 v2, vcc, s18, v2                          // 000000008CD0: 34040412
	s_nop 1                                                    // 000000008CD4: BF800001
	v_subb_co_u32_e32 v3, vcc, v10, v3, vcc                    // 000000008CD8: 3A06070A
	v_cmp_gt_u64_e32 vcc, s[74:75], v[2:3]                     // 000000008CDC: 7DD8044A
	s_and_b64 exec, exec, vcc                                  // 000000008CE0: 86FE6A7E
	s_cbranch_execz 90                                         // 000000008CE4: BF88005A <__ockl_dm_alloc+0x2550>
	s_memrealtime s[22:23]                                     // 000000008CE8: C0940580 00000000
	v_readfirstlane_b32 s18, v2                                // 000000008CF0: 7E240502
	s_sub_i32 s18, 0x4e20, s18                                 // 000000008CF4: 819212FF 00004E20
	s_waitcnt lgkmcnt(0)                                       // 000000008CFC: BF8CC07F
	s_add_u32 s18, s18, s22                                    // 000000008D00: 80121612
	s_addc_u32 s19, 0, s23                                     // 000000008D04: 82131780
	s_add_u32 s94, s22, 0x659                                  // 000000008D08: 805EFF16 00000659
	s_addc_u32 s95, 0, s23                                     // 000000008D10: 825F1780
	v_mov_b64_e32 v[2:3], s[94:95]                             // 000000008D14: 7E04705E
	v_cmp_le_u64_e32 vcc, s[18:19], v[2:3]                     // 000000008D18: 7DD60412
	s_cbranch_vccnz 11                                         // 000000008D1C: BF87000B <__ockl_dm_alloc+0x244c>
	s_sleep 0x7f                                               // 000000008D20: BF8E007F
	s_memrealtime s[22:23]                                     // 000000008D24: C0940580 00000000
	s_waitcnt lgkmcnt(0)                                       // 000000008D2C: BF8CC07F
	s_add_u32 s94, s22, 0x659                                  // 000000008D30: 805EFF16 00000659
	s_addc_u32 s95, s23, 0                                     // 000000008D38: 825F8017
	s_branch 65525                                             // 000000008D3C: BF82FFF5 <__ockl_dm_alloc+0x2414>
	s_sleep 63                                                 // 000000008D40: BF8E003F
	s_memrealtime s[22:23]                                     // 000000008D44: C0940580 00000000
	s_waitcnt lgkmcnt(0)                                       // 000000008D4C: BF8CC07F
	s_add_u32 s94, s22, 0x326                                  // 000000008D50: 805EFF16 00000326
	s_addc_u32 s95, s23, 0                                     // 000000008D58: 825F8017
	v_mov_b64_e32 v[2:3], s[94:95]                             // 000000008D5C: 7E04705E
	v_cmp_le_u64_e32 vcc, s[18:19], v[2:3]                     // 000000008D60: 7DD60412
	s_cbranch_vccz 65526                                       // 000000008D64: BF86FFF6 <__ockl_dm_alloc+0x2440>
	s_add_u32 s94, s22, 0x18c                                  // 000000008D68: 805EFF16 0000018C
	s_addc_u32 s95, s23, 0                                     // 000000008D70: 825F8017
	v_mov_b64_e32 v[2:3], s[94:95]                             // 000000008D74: 7E04705E
	v_cmp_le_u64_e32 vcc, s[18:19], v[2:3]                     // 000000008D78: 7DD60412
	s_cbranch_vccnz 14                                         // 000000008D7C: BF87000E <__ockl_dm_alloc+0x24b8>
	s_sleep 31                                                 // 000000008D80: BF8E001F
	s_memrealtime s[22:23]                                     // 000000008D84: C0940580 00000000
	s_waitcnt lgkmcnt(0)                                       // 000000008D8C: BF8CC07F
	s_add_u32 s94, s22, 0x18c                                  // 000000008D90: 805EFF16 0000018C
	s_addc_u32 s95, s23, 0                                     // 000000008D98: 825F8017
	v_mov_b64_e32 v[2:3], s[94:95]                             // 000000008D9C: 7E04705E
	v_cmp_gt_u64_e32 vcc, s[18:19], v[2:3]                     // 000000008DA0: 7DD80412
	s_cbranch_vccnz 65526                                      // 000000008DA4: BF87FFF6 <__ockl_dm_alloc+0x2480>
	s_branch 3                                                 // 000000008DA8: BF820003 <__ockl_dm_alloc+0x24b8>
	s_sleep 15                                                 // 000000008DAC: BF8E000F
	s_memrealtime s[22:23]                                     // 000000008DB0: C0940580 00000000
	s_waitcnt lgkmcnt(0)                                       // 000000008DB8: BF8CC07F
	s_add_u32 s94, s22, 0xc0                                   // 000000008DBC: 805EFF16 000000C0
	s_addc_u32 s95, s23, 0                                     // 000000008DC4: 825F8017
	v_mov_b64_e32 v[2:3], s[94:95]                             // 000000008DC8: 7E04705E
	v_cmp_le_u64_e32 vcc, s[18:19], v[2:3]                     // 000000008DCC: 7DD60412
	s_cbranch_vccz 65526                                       // 000000008DD0: BF86FFF6 <__ockl_dm_alloc+0x24ac>
	s_branch 3                                                 // 000000008DD4: BF820003 <__ockl_dm_alloc+0x24e4>
	s_sleep 7                                                  // 000000008DD8: BF8E0007
	s_memrealtime s[22:23]                                     // 000000008DDC: C0940580 00000000
	s_waitcnt lgkmcnt(0)                                       // 000000008DE4: BF8CC07F
	s_add_u32 s94, s22, 0x59                                   // 000000008DE8: 805EFF16 00000059
	s_addc_u32 s95, s23, 0                                     // 000000008DF0: 825F8017
	v_mov_b64_e32 v[2:3], s[94:95]                             // 000000008DF4: 7E04705E
	v_cmp_le_u64_e32 vcc, s[18:19], v[2:3]                     // 000000008DF8: 7DD60412
	s_cbranch_vccz 65526                                       // 000000008DFC: BF86FFF6 <__ockl_dm_alloc+0x24d8>
	s_branch 3                                                 // 000000008E00: BF820003 <__ockl_dm_alloc+0x2510>
	s_sleep 3                                                  // 000000008E04: BF8E0003
	s_memrealtime s[22:23]                                     // 000000008E08: C0940580 00000000
	s_waitcnt lgkmcnt(0)                                       // 000000008E10: BF8CC07F
	s_add_u32 s94, s22, 38                                     // 000000008E14: 805EA616
	s_addc_u32 s95, s23, 0                                     // 000000008E18: 825F8017
	v_mov_b64_e32 v[2:3], s[94:95]                             // 000000008E1C: 7E04705E
	v_cmp_le_u64_e32 vcc, s[18:19], v[2:3]                     // 000000008E20: 7DD60412
	s_cbranch_vccz 65527                                       // 000000008E24: BF86FFF7 <__ockl_dm_alloc+0x2504>
	v_mov_b64_e32 v[2:3], s[22:23]                             // 000000008E28: 7E047016
	v_cmp_le_u64_e32 vcc, s[18:19], v[2:3]                     // 000000008E2C: 7DD60412
	s_cbranch_vccnz 7                                          // 000000008E30: BF870007 <__ockl_dm_alloc+0x2550>
	s_sleep 1                                                  // 000000008E34: BF8E0001
	s_memrealtime s[22:23]                                     // 000000008E38: C0940580 00000000
	s_waitcnt lgkmcnt(0)                                       // 000000008E40: BF8CC07F
	v_mov_b64_e32 v[2:3], s[22:23]                             // 000000008E44: 7E047016
	v_cmp_gt_u64_e32 vcc, s[18:19], v[2:3]                     // 000000008E48: 7DD80412
	s_cbranch_vccnz 65529                                      // 000000008E4C: BF87FFF9 <__ockl_dm_alloc+0x2534>
	s_or_b64 exec, exec, s[16:17]                              // 000000008E50: 87FE107E
	v_mov_b32_e32 v2, s66                                      // 000000008E54: 7E040242
	s_and_saveexec_b64 s[16:17], s[6:7]                        // 000000008E58: BE902006
	s_cbranch_execz 2                                          // 000000008E5C: BF880002 <__ockl_dm_alloc+0x2568>
	global_load_dword v2, v[66:67], off offset:2304 sc1        // 000000008E60: DE508900 027F0042
	s_or_b64 exec, exec, s[16:17]                              // 000000008E68: 87FE107E
	s_waitcnt vmcnt(0)                                         // 000000008E6C: BF8C0F70
	v_readfirstlane_b32 s66, v2                                // 000000008E70: 7E840502
	s_and_b64 vcc, exec, s[14:15]                              // 000000008E74: 86EA0E7E
	s_cbranch_vccz 63535                                       // 000000008E78: BF86F82F <__ockl_dm_alloc+0x638>
	s_mov_b64 s[6:7], 0                                        // 000000008E7C: BE860180
	v_mov_b32_e32 v22, v6                                      // 000000008E80: 7E2C0306
	s_and_b64 s[6:7], s[6:7], exec                             // 000000008E84: 86867E06
	v_mov_b64_e32 v[2:3], v[64:65]                             // 000000008E88: 7E047140
	s_or_b64 exec, exec, s[92:93]                              // 000000008E8C: 87FE5C7E
	v_mov_b64_e32 v[64:65], v[2:3]                             // 000000008E90: 7E807102
	s_xor_b64 s[6:7], s[6:7], -1                               // 000000008E94: 8886C106
	s_and_b64 s[6:7], exec, s[6:7]                             // 000000008E98: 8686067E
	s_or_b64 s[90:91], s[6:7], s[90:91]                        // 000000008E9C: 87DA5A06
	s_andn2_b64 exec, exec, s[90:91]                           // 000000008EA0: 89FE5A7E
	s_cbranch_execnz 63342                                     // 000000008EA4: BF89F76E <__ockl_dm_alloc+0x360>
	s_or_b64 exec, exec, s[90:91]                              // 000000008EA8: 87FE5A7E
	s_mov_b64 s[4:5], 0                                        // 000000008EAC: BE840180
	s_and_b64 vcc, exec, s[4:5]                                // 000000008EB0: 86EA047E
	s_cbranch_vccz 2008                                        // 000000008EB4: BF8607D8 <__ockl_dm_alloc+0x4518>
	v_mbcnt_lo_u32_b32 v2, exec_lo, 0                          // 000000008EB8: D28C0002 0001007E
	v_mbcnt_hi_u32_b32 v70, exec_hi, v2                        // 000000008EC0: D28D0046 0002047F
	s_bcnt1_i32_b64 s94, exec                                  // 000000008EC8: BEDE0D7E
	v_cmp_eq_u32_e64 s[4:5], 0, v70                            // 000000008ECC: D0CA0004 00028C80
	s_cmp_eq_u32 s55, 0                                        // 000000008ED4: BF068037
	s_mov_b64 s[6:7], -1                                       // 000000008ED8: BE8601C1
	s_cbranch_scc1 124                                         // 000000008EDC: BF85007C <__ockl_dm_alloc+0x27d0>
	v_mov_b32_e32 v2, 0                                        // 000000008EE0: 7E040280
	s_and_saveexec_b64 s[10:11], s[4:5]                        // 000000008EE4: BE8A2004
	s_cbranch_execz 2                                          // 000000008EE8: BF880002 <__ockl_dm_alloc+0x25f4>
	global_load_dword v2, v[30:31], off sc1                    // 000000008EEC: DE508000 027F001E
	s_or_b64 exec, exec, s[10:11]                              // 000000008EF4: 87FE0A7E
	global_load_dword v10, v[32:33], off offset:8              // 000000008EF8: DC508008 0A7F0020
	v_cvt_f32_u32_e32 v3, s55                                  // 000000008F00: 7E060C37
	s_waitcnt vmcnt(1)                                         // 000000008F04: BF8C0F71
	v_readfirstlane_b32 s10, v2                                // 000000008F08: 7E140502
	s_mov_b32 s14, s55                                         // 000000008F0C: BE8E0037
	v_rcp_iflag_f32_e32 v3, v3                                 // 000000008F10: 7E064703
	v_add_u32_e32 v2, s10, v70                                 // 000000008F14: 68048C0A
	s_sub_i32 s10, 0, s55                                      // 000000008F18: 818A3780
	v_mul_f32_e32 v3, 0x4f7ffffe, v3                           // 000000008F1C: 0A0606FF 4F7FFFFE
	v_cvt_u32_f32_e32 v3, v3                                   // 000000008F24: 7E060F03
	v_mul_lo_u32 v11, s10, v3                                  // 000000008F28: D285000B 0002060A
	v_mul_hi_u32 v11, v3, v11                                  // 000000008F30: D286000B 00021703
	v_add_u32_e32 v11, v3, v11                                 // 000000008F38: 68161703
	v_mul_hi_u32 v3, v2, v11                                   // 000000008F3C: D2860003 00021702
	v_mul_lo_u32 v3, v3, s55                                   // 000000008F44: D2850003 00006F03
	v_sub_u32_e32 v2, v2, v3                                   // 000000008F4C: 6A040702
	v_subrev_u32_e32 v3, s55, v2                               // 000000008F50: 6C060437
	v_cmp_le_u32_e32 vcc, s55, v2                              // 000000008F54: 7D960437
	s_nop 1                                                    // 000000008F58: BF800001
	v_cndmask_b32_e32 v2, v2, v3, vcc                          // 000000008F5C: 00040702
	v_subrev_u32_e32 v3, s55, v2                               // 000000008F60: 6C060437
	v_cmp_le_u32_e32 vcc, s55, v2                              // 000000008F64: 7D960437
	s_nop 1                                                    // 000000008F68: BF800001
	v_cndmask_b32_e32 v13, v2, v3, vcc                         // 000000008F6C: 001A0702
	v_cmp_lt_u32_e32 vcc, s50, v13                             // 000000008F70: 7D921A32
	v_mov_b32_e32 v22, v13                                     // 000000008F74: 7E2C030D
	v_mov_b64_e32 v[2:3], v[36:37]                             // 000000008F78: 7E047124
	s_and_saveexec_b64 s[10:11], vcc                           // 000000008F7C: BE8A206A
	s_cbranch_execz 9                                          // 000000008F80: BF880009 <__ockl_dm_alloc+0x26a8>
	v_add_u32_e32 v2, 0xffffff00, v13                          // 000000008F84: 68041AFF FFFFFF00
	v_lshrrev_b32_e32 v2, 8, v2                                // 000000008F8C: 20040488
	v_mad_u64_u32 v[2:3], s[12:13], v2, 24, v[36:37]           // 000000008F90: D1E80C02 04913102
	global_load_dwordx2 v[2:3], v[2:3], off sc1                // 000000008F98: DE548000 027F0002
	v_and_b32_e32 v22, 0xff, v13                               // 000000008FA0: 262C1AFF 000000FF
	s_or_b64 exec, exec, s[10:11]                              // 000000008FA8: 87FE0A7E
	s_waitcnt vmcnt(0)                                         // 000000008FAC: BF8C0F70
	v_mad_u64_u32 v[2:3], s[10:11], v22, 24, v[2:3]            // 000000008FB0: D1E80A02 04093116
	global_load_dword v2, v[2:3], off offset:16 sc1            // 000000008FB8: DE508010 027F0002
	s_waitcnt vmcnt(0)                                         // 000000008FC0: BF8C0F70
	v_cmp_lt_u32_e32 vcc, v2, v10                              // 000000008FC4: 7D921502
	s_cbranch_vccz 6                                           // 000000008FC8: BF860006 <__ockl_dm_alloc+0x26e4>
	s_ff1_i32_b64 s10, vcc                                     // 000000008FCC: BE8A116A
	s_lshl_b32 s10, s10, 2                                     // 000000008FD0: 8E0A820A
	v_mov_b32_e32 v2, s10                                      // 000000008FD4: 7E04020A
	ds_bpermute_b32 v2, v2, v13                                // 000000008FD8: D87E0000 02000D02
	s_branch 1                                                 // 000000008FE0: BF820001 <__ockl_dm_alloc+0x26e8>
	v_mov_b32_e32 v2, -1                                       // 000000008FE4: 7E0402C1
	s_waitcnt lgkmcnt(0)                                       // 000000008FE8: BF8CC07F
	v_readfirstlane_b32 s15, v2                                // 000000008FEC: 7E1E0502
	s_cmp_eq_u32 s15, -1                                       // 000000008FF0: BF06C10F
	s_cselect_b64 s[10:11], -1, 0                              // 000000008FF4: 858A80C1
	s_mov_b64 s[12:13], -1                                     // 000000008FF8: BE8C01C1
	s_and_b64 vcc, exec, s[10:11]                              // 000000008FFC: 86EA0A7E
	s_cbranch_vccnz 16                                         // 000000009000: BF870010 <__ockl_dm_alloc+0x2744>
	s_cmpk_lt_u32 s15, 0x100                                   // 000000009004: B60F0100
	v_mov_b64_e32 v[2:3], v[36:37]                             // 000000009008: 7E047124
	s_cbranch_scc1 9                                           // 00000000900C: BF850009 <__ockl_dm_alloc+0x2734>
	s_add_i32 s12, s15, 0xffffff00                             // 000000009010: 810CFF0F FFFFFF00
	s_lshr_b32 s12, s12, 8                                     // 000000009018: 8F0C880C
	v_mad_u64_u32 v[2:3], s[12:13], s12, 24, v[36:37]          // 00000000901C: D1E80C02 0491300C
	global_load_dwordx2 v[2:3], v[2:3], off sc1                // 000000009024: DE548000 027F0002
	s_and_b32 s15, s15, 0xff                                   // 00000000902C: 860FFF0F 000000FF
	s_waitcnt vmcnt(0)                                         // 000000009034: BF8C0F70
	v_mad_u64_u32 v[2:3], s[12:13], s15, 24, v[2:3]            // 000000009038: D1E80C02 0409300F
	s_mov_b64 s[12:13], 0                                      // 000000009040: BE8C0180
	s_and_b64 vcc, exec, s[12:13]                              // 000000009044: 86EA0C7E
	s_cbranch_vccz 21                                          // 000000009048: BF860015 <__ockl_dm_alloc+0x27a0>
	v_add_u32_e32 v2, s94, v13                                 // 00000000904C: 68041A5E
	v_mul_hi_u32 v3, v2, v11                                   // 000000009050: D2860003 00021702
	v_mul_lo_u32 v3, v3, s55                                   // 000000009058: D2850003 00006F03
	v_sub_u32_e32 v2, v2, v3                                   // 000000009060: 6A040702
	v_subrev_u32_e32 v3, s55, v2                               // 000000009064: 6C060437
	v_cmp_le_u32_e32 vcc, s55, v2                              // 000000009068: 7D960437
	s_nop 1                                                    // 00000000906C: BF800001
	v_cndmask_b32_e32 v2, v2, v3, vcc                          // 000000009070: 00040702
	v_subrev_u32_e32 v3, s55, v2                               // 000000009074: 6C060437
	v_cmp_le_u32_e32 vcc, s55, v2                              // 000000009078: 7D960437
	s_nop 1                                                    // 00000000907C: BF800001
	v_cndmask_b32_e32 v13, v2, v3, vcc                         // 000000009080: 001A0702
	s_and_saveexec_b64 s[12:13], s[4:5]                        // 000000009084: BE8C2004
	s_cbranch_execz 2                                          // 000000009088: BF880002 <__ockl_dm_alloc+0x2794>
	global_store_dword v[30:31], v13, off sc1                  // 00000000908C: DE708000 007F0D1E
	s_or_b64 exec, exec, s[12:13]                              // 000000009094: 87FE0C7E
	s_sub_i32 s14, s14, s94                                    // 000000009098: 818E5E0E
	s_branch 1                                                 // 00000000909C: BF820001 <__ockl_dm_alloc+0x27a4>
	v_mov_b64_e32 v[64:65], v[2:3]                             // 0000000090A0: 7E807102
	s_mov_b64 s[12:13], -1                                     // 0000000090A4: BE8C01C1
	s_andn2_b64 vcc, exec, s[10:11]                            // 0000000090A8: 89EA0A7E
	s_mov_b64 s[10:11], -1                                     // 0000000090AC: BE8A01C1
	s_cbranch_vccnz 3                                          // 0000000090B0: BF870003 <__ockl_dm_alloc+0x27c0>
	s_cmp_lt_i32 s14, 1                                        // 0000000090B4: BF04810E
	s_mov_b64 s[12:13], 0                                      // 0000000090B8: BE8C0180
	s_cselect_b64 s[10:11], -1, 0                              // 0000000090BC: 858A80C1
	s_andn2_b64 vcc, exec, s[10:11]                            // 0000000090C0: 89EA0A7E
	s_cbranch_vccnz 65450                                      // 0000000090C4: BF87FFAA <__ockl_dm_alloc+0x2670>
	s_xor_b64 s[10:11], s[12:13], -1                           // 0000000090C8: 888AC10C
	s_branch 1                                                 // 0000000090CC: BF820001 <__ockl_dm_alloc+0x27d4>
	s_mov_b64 s[10:11], -1                                     // 0000000090D0: BE8A01C1
	s_and_b64 vcc, exec, s[10:11]                              // 0000000090D4: 86EA0A7E
	s_cbranch_vccz 1743                                        // 0000000090D8: BF8606CF <__ockl_dm_alloc+0x4318>
	v_mbcnt_lo_u32_b32 v2, exec_lo, 0                          // 0000000090DC: D28C0002 0001007E
	v_mbcnt_hi_u32_b32 v2, exec_hi, v2                         // 0000000090E4: D28D0002 0002047F
	v_cmp_eq_u32_e64 s[6:7], 0, v2                             // 0000000090EC: D0CA0006 00020480
	v_mov_b32_e32 v2, 0                                        // 0000000090F4: 7E040280
	s_and_saveexec_b64 s[10:11], s[6:7]                        // 0000000090F8: BE8A2006
	s_cbranch_execz 2                                          // 0000000090FC: BF880002 <__ockl_dm_alloc+0x2808>
	global_load_dword v2, v[30:31], off offset:2048 sc1        // 000000009100: DE508800 027F001E
	s_or_b64 exec, exec, s[10:11]                              // 000000009108: 87FE0A7E
	s_waitcnt vmcnt(0)                                         // 00000000910C: BF8C0F70
	v_readfirstlane_b32 s95, v2                                // 000000009110: 7EBE0502
	s_cmp_eq_u32 s95, 0x10100                                  // 000000009114: BF06FF5F 00010100
	s_cbranch_scc1 852                                         // 00000000911C: BF850354 <__ockl_dm_alloc+0x3570>
	v_mov_b32_e32 v2, 0                                        // 000000009120: 7E040280
	s_and_saveexec_b64 s[10:11], s[6:7]                        // 000000009124: BE8A2006
	s_cbranch_execz 7                                          // 000000009128: BF880007 <__ockl_dm_alloc+0x2848>
	v_mov_b32_e32 v53, v12                                     // 00000000912C: 7E6A030C
	global_atomic_cmpswap v2, v[38:39], v[52:53], off sc0      // 000000009130: DD058000 027F3426
	s_waitcnt vmcnt(0)                                         // 000000009138: BF8C0F70
	v_cmp_ne_u32_e32 vcc, 0, v2                                // 00000000913C: 7D9A0480
	s_nop 1                                                    // 000000009140: BF800001
	v_cndmask_b32_e32 v2, v52, v2, vcc                         // 000000009144: 00040534
	s_or_b64 exec, exec, s[10:11]                              // 000000009148: 87FE0A7E
	v_readfirstlane_b32 s30, v2                                // 00000000914C: 7E3C0502
	s_cmp_lg_u32 s95, s30                                      // 000000009150: BF071E5F
	s_cbranch_scc1 841                                         // 000000009154: BF850349 <__ockl_dm_alloc+0x357c>
	v_mbcnt_lo_u32_b32 v3, exec_lo, 0                          // 000000009158: D28C0003 0001007E
	v_mbcnt_hi_u32_b32 v3, exec_hi, v3                         // 000000009160: D28D0003 0002067F
	v_mov_b32_e32 v2, 0                                        // 000000009168: 7E040280
	v_cmp_eq_u32_e64 s[10:11], 0, v3                           // 00000000916C: D0CA000A 00020680
	s_and_saveexec_b64 s[12:13], s[10:11]                      // 000000009174: BE8C200A
	s_cbranch_execz 2                                          // 000000009178: BF880002 <__ockl_dm_alloc+0x2884>
	global_load_dword v2, v[38:39], off sc1                    // 00000000917C: DE508000 027F0026
	s_or_b64 exec, exec, s[12:13]                              // 000000009184: 87FE0C7E
	s_waitcnt vmcnt(0)                                         // 000000009188: BF8C0F70
	v_readfirstlane_b32 s34, v2                                // 00000000918C: 7E440502
	s_cmp_eq_u32 s34, 0x10100                                  // 000000009190: BF06FF22 00010100
	s_mov_b32 s18, 2                                           // 000000009198: BE920082
	s_cbranch_scc1 699                                         // 00000000919C: BF8502BB <__ockl_dm_alloc+0x338c>
	v_mov_b32_e32 v2, 1                                        // 0000000091A0: 7E040281
	s_and_saveexec_b64 s[12:13], s[10:11]                      // 0000000091A4: BE8C200A
	s_cbranch_execz 24                                         // 0000000091A8: BF880018 <__ockl_dm_alloc+0x290c>
	global_load_dwordx2 v[24:25], v[48:49], off sc1            // 0000000091AC: DE548000 187F0030
	s_memrealtime s[16:17]                                     // 0000000091B4: C0940400 00000000
	s_waitcnt lgkmcnt(0)                                       // 0000000091BC: BF8CC07F
	v_mov_b32_e32 v3, s17                                      // 0000000091C0: 7E060211
	s_waitcnt vmcnt(0)                                         // 0000000091C4: BF8C0F70
	v_sub_co_u32_e32 v2, vcc, s16, v24                         // 0000000091C8: 34043010
	s_nop 1                                                    // 0000000091CC: BF800001
	v_subb_co_u32_e32 v3, vcc, v3, v25, vcc                    // 0000000091D0: 3A063303
	v_cmp_lt_u64_e32 vcc, s[60:61], v[2:3]                     // 0000000091D4: 7DD2043C
	v_mov_b32_e32 v2, 1                                        // 0000000091D8: 7E040281
	s_and_saveexec_b64 s[14:15], vcc                           // 0000000091DC: BE8E206A
	s_cbranch_execz 9                                          // 0000000091E0: BF880009 <__ockl_dm_alloc+0x2908>
	v_mov_b32_e32 v22, s16                                     // 0000000091E4: 7E2C0210
	v_mov_b32_e32 v23, s17                                     // 0000000091E8: 7E2E0211
	global_atomic_cmpswap_x2 v[2:3], v[48:49], v[22:25], off sc0// 0000000091EC: DD858000 027F1630
	s_waitcnt vmcnt(0)                                         // 0000000091F4: BF8C0F70
	v_cmp_eq_u64_e32 vcc, v[2:3], v[24:25]                     // 0000000091F8: 7DD43102
	s_nop 1                                                    // 0000000091FC: BF800001
	v_cndmask_b32_e64 v2, 1, 2, vcc                            // 000000009200: D1000002 01A90481
	s_or_b64 exec, exec, s[14:15]                              // 000000009208: 87FE0E7E
	s_or_b64 exec, exec, s[12:13]                              // 00000000920C: 87FE0C7E
	v_readfirstlane_b32 s31, v2                                // 000000009210: 7E3E0502
	s_cmp_eq_u32 s31, 1                                        // 000000009214: BF06811F
	s_mov_b32 s18, 1                                           // 000000009218: BE920081
	s_cbranch_scc1 667                                         // 00000000921C: BF85029B <__ockl_dm_alloc+0x338c>
	v_mov_b32_e32 v3, 0                                        // 000000009220: 7E060280
	v_mov_b32_e32 v2, v3                                       // 000000009224: 7E040303
	s_and_saveexec_b64 s[14:15], s[10:11]                      // 000000009228: BE8E200A
	s_cbranch_execz 288                                        // 00000000922C: BF880120 <__ockl_dm_alloc+0x2db0>
	s_load_dwordx2 s[16:17], s[8:9], 0x50                      // 000000009230: C0060404 00000050
	v_readfirstlane_b32 s12, v102                              // 000000009238: 7E180566
	v_mov_b64_e32 v[2:3], 0                                    // 00000000923C: 7E047080
	s_nop 0                                                    // 000000009240: BF800000
	v_cmp_eq_u32_e64 s[12:13], s12, v102                       // 000000009244: D0CA000C 0002CC0C
	s_and_saveexec_b64 s[18:19], s[12:13]                      // 00000000924C: BE92200C
	s_cbranch_execz 65                                         // 000000009250: BF880041 <__ockl_dm_alloc+0x2a58>
	s_waitcnt lgkmcnt(0)                                       // 000000009254: BF8CC07F
	global_load_dwordx2 v[24:25], v12, s[16:17] offset:24 sc0 sc1// 000000009258: DE558018 1810000C
	s_waitcnt vmcnt(0)                                         // 000000009260: BF8C0F70
	buffer_inv sc0 sc1                                         // 000000009264: E0A4C000 00000000
	global_load_dwordx2 v[2:3], v12, s[16:17] offset:40        // 00000000926C: DC548028 0210000C
	global_load_dwordx2 v[10:11], v12, s[16:17]                // 000000009274: DC548000 0A10000C
	s_waitcnt vmcnt(1)                                         // 00000000927C: BF8C0F71
	v_and_b32_e32 v2, v2, v24                                  // 000000009280: 26043102
	v_and_b32_e32 v3, v3, v25                                  // 000000009284: 26063303
	v_mul_lo_u32 v3, v3, 24                                    // 000000009288: D2850003 00013103
	v_mul_hi_u32 v13, v2, 24                                   // 000000009290: D286000D 00013102
	v_add_u32_e32 v3, v13, v3                                  // 000000009298: 6806070D
	v_mul_lo_u32 v2, v2, 24                                    // 00000000929C: D2850002 00013102
	s_waitcnt vmcnt(0)                                         // 0000000092A4: BF8C0F70
	v_lshl_add_u64 v[2:3], v[10:11], 0, v[2:3]                 // 0000000092A8: D2080002 0409010A
	global_load_dwordx2 v[22:23], v[2:3], off sc0 sc1          // 0000000092B0: DE558000 167F0002
	s_waitcnt vmcnt(0)                                         // 0000000092B8: BF8C0F70
	global_atomic_cmpswap_x2 v[2:3], v12, v[22:25], s[16:17] offset:24 sc0 sc1// 0000000092BC: DF858018 0210160C
	s_waitcnt vmcnt(0)                                         // 0000000092C4: BF8C0F70
	buffer_inv sc0 sc1                                         // 0000000092C8: E0A4C000 00000000
	v_cmp_ne_u64_e32 vcc, v[2:3], v[24:25]                     // 0000000092D0: 7DDA3102
	s_and_saveexec_b64 s[22:23], vcc                           // 0000000092D4: BE96206A
	s_cbranch_execz 30                                         // 0000000092D8: BF88001E <__ockl_dm_alloc+0x2a54>
	s_mov_b64 s[90:91], 0                                      // 0000000092DC: BEDA0180
	s_sleep 1                                                  // 0000000092E0: BF8E0001
	global_load_dwordx2 v[10:11], v12, s[16:17] offset:40      // 0000000092E4: DC548028 0A10000C
	global_load_dwordx2 v[22:23], v12, s[16:17]                // 0000000092EC: DC548000 1610000C
	v_mov_b64_e32 v[24:25], v[2:3]                             // 0000000092F4: 7E307102
	s_waitcnt vmcnt(1)                                         // 0000000092F8: BF8C0F71
	v_and_b32_e32 v2, v10, v24                                 // 0000000092FC: 2604310A
	s_waitcnt vmcnt(0)                                         // 000000009300: BF8C0F70
	v_mad_u64_u32 v[2:3], s[92:93], v2, 24, v[22:23]           // 000000009304: D1E85C02 04593102
	v_and_b32_e32 v11, v11, v25                                // 00000000930C: 2616330B
	v_mov_b32_e32 v10, v3                                      // 000000009310: 7E140303
	v_mad_u64_u32 v[10:11], s[92:93], v11, 24, v[10:11]        // 000000009314: D1E85C0A 0429310B
	v_mov_b32_e32 v3, v10                                      // 00000000931C: 7E06030A
	global_load_dwordx2 v[22:23], v[2:3], off sc0 sc1          // 000000009320: DE558000 167F0002
	s_waitcnt vmcnt(0)                                         // 000000009328: BF8C0F70
	global_atomic_cmpswap_x2 v[2:3], v12, v[22:25], s[16:17] offset:24 sc0 sc1// 00000000932C: DF858018 0210160C
	s_waitcnt vmcnt(0)                                         // 000000009334: BF8C0F70
	buffer_inv sc0 sc1                                         // 000000009338: E0A4C000 00000000
	v_cmp_eq_u64_e32 vcc, v[2:3], v[24:25]                     // 000000009340: 7DD43102
	s_or_b64 s[90:91], vcc, s[90:91]                           // 000000009344: 87DA5A6A
	s_andn2_b64 exec, exec, s[90:91]                           // 000000009348: 89FE5A7E
	s_cbranch_execnz 65508                                     // 00000000934C: BF89FFE4 <__ockl_dm_alloc+0x29e0>
	s_or_b64 exec, exec, s[90:91]                              // 000000009350: 87FE5A7E
	s_or_b64 exec, exec, s[22:23]                              // 000000009354: 87FE167E
	s_or_b64 exec, exec, s[18:19]                              // 000000009358: 87FE127E
	s_waitcnt lgkmcnt(0)                                       // 00000000935C: BF8CC07F
	global_load_dwordx2 v[10:11], v12, s[16:17] offset:40      // 000000009360: DC548028 0A10000C
	global_load_dwordx4 v[22:25], v12, s[16:17]                // 000000009368: DC5C8000 1610000C
	v_readfirstlane_b32 s19, v3                                // 000000009370: 7E260503
	v_readfirstlane_b32 s18, v2                                // 000000009374: 7E240502
	s_mov_b64 s[22:23], exec                                   // 000000009378: BE96017E
	s_waitcnt vmcnt(1)                                         // 00000000937C: BF8C0F71
	v_readfirstlane_b32 s90, v10                               // 000000009380: 7EB4050A
	v_readfirstlane_b32 s91, v11                               // 000000009384: 7EB6050B
	s_and_b64 s[90:91], s[90:91], s[18:19]                     // 000000009388: 86DA125A
	s_mul_i32 s20, s91, 24                                     // 00000000938C: 9214985B
	s_mul_hi_u32 s92, s90, 24                                  // 000000009390: 965C985A
	s_add_i32 s93, s92, s20                                    // 000000009394: 815D145C
	s_mul_i32 s92, s90, 24                                     // 000000009398: 925C985A
	s_waitcnt vmcnt(0)                                         // 00000000939C: BF8C0F70
	v_lshl_add_u64 v[10:11], v[22:23], 0, s[92:93]             // 0000000093A0: D208000A 01710116
	s_and_saveexec_b64 s[92:93], s[12:13]                      // 0000000093A8: BEDC200C
	s_cbranch_execz 3                                          // 0000000093AC: BF880003 <__ockl_dm_alloc+0x2abc>
	v_mov_b64_e32 v[2:3], s[22:23]                             // 0000000093B0: 7E047016
	global_store_dwordx4 v[10:11], v[2:5], off offset:8        // 0000000093B4: DC7C8008 007F020A
	s_or_b64 exec, exec, s[92:93]                              // 0000000093BC: 87FE5C7E
	s_lshl_b64 s[22:23], s[90:91], 12                          // 0000000093C0: 8E968C5A
	v_lshl_add_u64 v[2:3], v[24:25], 0, s[22:23]               // 0000000093C4: D2080002 00590118
	s_mov_b32 s22, s21                                         // 0000000093CC: BE960015
	s_mov_b32 s23, s21                                         // 0000000093D0: BE970015
	s_mov_b32 s20, s21                                         // 0000000093D4: BE940015
	v_mov_b64_e32 v[68:69], s[22:23]                           // 0000000093D8: 7E887016
	v_lshlrev_b32_e32 v28, 6, v102                             // 0000000093DC: 2438CC86
	v_readfirstlane_b32 s90, v2                                // 0000000093E0: 7EB40502
	v_readfirstlane_b32 s91, v3                                // 0000000093E4: 7EB60503
	v_mov_b64_e32 v[66:67], s[20:21]                           // 0000000093E8: 7E847014
	s_nop 3                                                    // 0000000093EC: BF800003
	global_store_dwordx4 v28, v[14:17], s[90:91]               // 0000000093F0: DC7C8000 005A0E1C
	global_store_dwordx4 v28, v[66:69], s[90:91] offset:16     // 0000000093F8: DC7C8010 005A421C
	global_store_dwordx4 v28, v[66:69], s[90:91] offset:32     // 000000009400: DC7C8020 005A421C
	global_store_dwordx4 v28, v[66:69], s[90:91] offset:48     // 000000009408: DC7C8030 005A421C
	s_and_saveexec_b64 s[22:23], s[12:13]                      // 000000009410: BE96200C
	s_cbranch_execz 84                                         // 000000009414: BF880054 <__ockl_dm_alloc+0x2c68>
	global_load_dwordx2 v[82:83], v12, s[16:17] offset:32 sc0 sc1// 000000009418: DE558020 5210000C
	global_load_dwordx2 v[24:25], v12, s[16:17] offset:40      // 000000009420: DC548028 1810000C
	v_mov_b32_e32 v80, s18                                     // 000000009428: 7EA00212
	v_mov_b32_e32 v81, s19                                     // 00000000942C: 7EA20213
	s_waitcnt vmcnt(0)                                         // 000000009430: BF8C0F70
	v_and_b32_e32 v13, s18, v24                                // 000000009434: 261A3012
	v_and_b32_e32 v24, s19, v25                                // 000000009438: 26303213
	v_mul_lo_u32 v25, v24, 24                                  // 00000000943C: D2850019 00013118
	v_mul_hi_u32 v29, v13, 24                                  // 000000009444: D286001D 0001310D
	v_mul_lo_u32 v24, v13, 24                                  // 00000000944C: D2850018 0001310D
	v_add_u32_e32 v25, v29, v25                                // 000000009454: 6832331D
	v_lshl_add_u64 v[66:67], v[22:23], 0, v[24:25]             // 000000009458: D2080042 04610116
	global_store_dwordx2 v[66:67], v[82:83], off               // 000000009460: DC748000 007F5242
	buffer_wbl2 sc0 sc1                                        // 000000009468: E0A0C000 00000000
	s_waitcnt vmcnt(0)                                         // 000000009470: BF8C0F70
	global_atomic_cmpswap_x2 v[24:25], v12, v[80:83], s[16:17] offset:32 sc0 sc1// 000000009474: DF858020 1810500C
	s_waitcnt vmcnt(0)                                         // 00000000947C: BF8C0F70
	v_cmp_ne_u64_e32 vcc, v[24:25], v[82:83]                   // 000000009480: 7DDAA518
	s_and_saveexec_b64 s[90:91], vcc                           // 000000009484: BEDA206A
	s_cbranch_execz 17                                         // 000000009488: BF880011 <__ockl_dm_alloc+0x2bd0>
	s_mov_b64 s[92:93], 0                                      // 00000000948C: BEDC0180
	s_sleep 1                                                  // 000000009490: BF8E0001
	global_store_dwordx2 v[66:67], v[24:25], off               // 000000009494: DC748000 007F1842
	v_mov_b32_e32 v22, s18                                     // 00000000949C: 7E2C0212
	v_mov_b32_e32 v23, s19                                     // 0000000094A0: 7E2E0213
	buffer_wbl2 sc0 sc1                                        // 0000000094A4: E0A0C000 00000000
	s_waitcnt vmcnt(0)                                         // 0000000094AC: BF8C0F70
	global_atomic_cmpswap_x2 v[22:23], v12, v[22:25], s[16:17] offset:32 sc0 sc1// 0000000094B0: DF858020 1610160C
	s_waitcnt vmcnt(0)                                         // 0000000094B8: BF8C0F70
	v_cmp_eq_u64_e32 vcc, v[22:23], v[24:25]                   // 0000000094BC: 7DD43116
	s_or_b64 s[92:93], vcc, s[92:93]                           // 0000000094C0: 87DC5C6A
	v_mov_b64_e32 v[24:25], v[22:23]                           // 0000000094C4: 7E307116
	s_andn2_b64 exec, exec, s[92:93]                           // 0000000094C8: 89FE5C7E
	s_cbranch_execnz 65520                                     // 0000000094CC: BF89FFF0 <__ockl_dm_alloc+0x2b90>
	s_or_b64 exec, exec, s[90:91]                              // 0000000094D0: 87FE5A7E
	global_load_dwordx2 v[22:23], v12, s[16:17] offset:16      // 0000000094D4: DC548010 1610000C
	s_mov_b64 s[92:93], exec                                   // 0000000094DC: BEDC017E
	v_mbcnt_lo_u32_b32 v13, s92, 0                             // 0000000094E0: D28C000D 0001005C
	v_mbcnt_hi_u32_b32 v13, s93, v13                           // 0000000094E8: D28D000D 00021A5D
	v_cmp_eq_u32_e32 vcc, 0, v13                               // 0000000094F0: 7D941A80
	s_and_saveexec_b64 s[90:91], vcc                           // 0000000094F4: BEDA206A
	s_cbranch_execz 8                                          // 0000000094F8: BF880008 <__ockl_dm_alloc+0x2c1c>
	s_bcnt1_i32_b64 s20, s[92:93]                              // 0000000094FC: BE940D5C
	v_mov_b32_e32 v24, s20                                     // 000000009500: 7E300214
	v_mov_b32_e32 v25, v12                                     // 000000009504: 7E32030C
	buffer_wbl2 sc0 sc1                                        // 000000009508: E0A0C000 00000000
	s_waitcnt vmcnt(0)                                         // 000000009510: BF8C0F70
	global_atomic_add_x2 v[22:23], v[24:25], off offset:8 sc1  // 000000009514: DF888008 007F1816
	s_or_b64 exec, exec, s[90:91]                              // 00000000951C: 87FE5A7E
	s_waitcnt vmcnt(0)                                         // 000000009520: BF8C0F70
	global_load_dwordx2 v[24:25], v[22:23], off offset:16      // 000000009524: DC548010 187F0016
	s_waitcnt vmcnt(0)                                         // 00000000952C: BF8C0F70
	v_cmp_eq_u64_e32 vcc, 0, v[24:25]                          // 000000009530: 7DD43080
	s_cbranch_vccnz 12                                         // 000000009534: BF87000C <__ockl_dm_alloc+0x2c68>
	global_load_dword v22, v[22:23], off offset:24             // 000000009538: DC508018 167F0016
	v_mov_b32_e32 v23, v12                                     // 000000009540: 7E2E030C
	s_waitcnt vmcnt(0)                                         // 000000009544: BF8C0F70
	v_readfirstlane_b32 s20, v22                               // 000000009548: 7E280516
	s_and_b32 m0, s20, 0xffffff                                // 00000000954C: 867CFF14 00FFFFFF
	buffer_wbl2 sc0 sc1                                        // 000000009554: E0A0C000 00000000
	global_store_dwordx2 v[24:25], v[22:23], off sc0 sc1       // 00000000955C: DE758000 007F1618
	s_sendmsg sendmsg(MSG_INTERRUPT)                           // 000000009564: BF900001
	s_or_b64 exec, exec, s[22:23]                              // 000000009568: 87FE167E
	v_mov_b32_e32 v29, v12                                     // 00000000956C: 7E3A030C
	v_lshl_add_u64 v[2:3], v[2:3], 0, v[28:29]                 // 000000009570: D2080002 04710102
	v_mov_b32_e32 v13, 1                                       // 000000009578: 7E1A0281
	s_and_saveexec_b64 s[22:23], s[12:13]                      // 00000000957C: BE96200C
	s_cbranch_execz 6                                          // 000000009580: BF880006 <__ockl_dm_alloc+0x2c9c>
	global_load_dword v13, v[10:11], off offset:20 sc0 sc1     // 000000009584: DE518014 0D7F000A
	s_waitcnt vmcnt(0)                                         // 00000000958C: BF8C0F70
	buffer_inv sc0 sc1                                         // 000000009590: E0A4C000 00000000
	v_and_b32_e32 v13, 1, v13                                  // 000000009598: 261A1A81
	s_or_b64 exec, exec, s[22:23]                              // 00000000959C: 87FE167E
	v_readfirstlane_b32 s20, v13                               // 0000000095A0: 7E28050D
	s_cmp_eq_u32 s20, 0                                        // 0000000095A4: BF068014
	s_cbranch_scc1 3                                           // 0000000095A8: BF850003 <__ockl_dm_alloc+0x2cb8>
	s_mov_b64 s[22:23], 0                                      // 0000000095AC: BE960180
	s_sleep 1                                                  // 0000000095B0: BF8E0001
	s_branch 1                                                 // 0000000095B4: BF820001 <__ockl_dm_alloc+0x2cbc>
	s_mov_b64 s[22:23], -1                                     // 0000000095B8: BE9601C1
	s_andn2_b64 vcc, exec, s[22:23]                            // 0000000095BC: 89EA167E
	s_cbranch_vccnz 65517                                      // 0000000095C0: BF87FFED <__ockl_dm_alloc+0x2c78>
	global_load_dwordx2 v[2:3], v[2:3], off                    // 0000000095C4: DC548000 027F0002
	s_and_saveexec_b64 s[22:23], s[12:13]                      // 0000000095CC: BE96200C
	s_cbranch_execz 54                                         // 0000000095D0: BF880036 <__ockl_dm_alloc+0x2dac>
	global_load_dwordx2 v[10:11], v12, s[16:17] offset:40      // 0000000095D4: DC548028 0A10000C
	global_load_dwordx2 v[68:69], v12, s[16:17] offset:24 sc0 sc1// 0000000095DC: DE558018 4410000C
	global_load_dwordx2 v[22:23], v12, s[16:17]                // 0000000095E4: DC548000 1610000C
	s_waitcnt vmcnt(2)                                         // 0000000095EC: BF8C0F72
	v_readfirstlane_b32 s90, v10                               // 0000000095F0: 7EB4050A
	v_readfirstlane_b32 s91, v11                               // 0000000095F4: 7EB6050B
	s_add_u32 s20, s90, 1                                      // 0000000095F8: 8014815A
	s_addc_u32 s92, s91, 0                                     // 0000000095FC: 825C805B
	s_add_u32 s12, s20, s18                                    // 000000009600: 800C1214
	s_addc_u32 s13, s92, s19                                   // 000000009604: 820D135C
	s_cmp_eq_u64 s[12:13], 0                                   // 000000009608: BF12800C
	s_cselect_b32 s13, s92, s13                                // 00000000960C: 850D0D5C
	s_cselect_b32 s12, s20, s12                                // 000000009610: 850C0C14
	s_and_b64 s[18:19], s[12:13], s[90:91]                     // 000000009614: 86925A0C
	s_mul_i32 s19, s19, 24                                     // 000000009618: 92139813
	s_mul_hi_u32 s20, s18, 24                                  // 00000000961C: 96149812
	s_mul_i32 s18, s18, 24                                     // 000000009620: 92129812
	s_add_i32 s19, s20, s19                                    // 000000009624: 81131314
	s_waitcnt vmcnt(0)                                         // 000000009628: BF8C0F70
	v_lshl_add_u64 v[10:11], v[22:23], 0, s[18:19]             // 00000000962C: D208000A 00490116
	v_mov_b32_e32 v66, s12                                     // 000000009634: 7E84020C
	global_store_dwordx2 v[10:11], v[68:69], off               // 000000009638: DC748000 007F440A
	v_mov_b32_e32 v67, s13                                     // 000000009640: 7E86020D
	buffer_wbl2 sc0 sc1                                        // 000000009644: E0A0C000 00000000
	s_waitcnt vmcnt(0)                                         // 00000000964C: BF8C0F70
	global_atomic_cmpswap_x2 v[24:25], v12, v[66:69], s[16:17] offset:24 sc0 sc1// 000000009650: DF858018 1810420C
	s_waitcnt vmcnt(0)                                         // 000000009658: BF8C0F70
	v_cmp_ne_u64_e32 vcc, v[24:25], v[68:69]                   // 00000000965C: 7DDA8918
	s_and_b64 exec, exec, vcc                                  // 000000009660: 86FE6A7E
	s_cbranch_execz 17                                         // 000000009664: BF880011 <__ockl_dm_alloc+0x2dac>
	s_mov_b64 s[18:19], 0                                      // 000000009668: BE920180
	s_sleep 1                                                  // 00000000966C: BF8E0001
	global_store_dwordx2 v[10:11], v[24:25], off               // 000000009670: DC748000 007F180A
	v_mov_b32_e32 v22, s12                                     // 000000009678: 7E2C020C
	v_mov_b32_e32 v23, s13                                     // 00000000967C: 7E2E020D
	buffer_wbl2 sc0 sc1                                        // 000000009680: E0A0C000 00000000
	s_waitcnt vmcnt(0)                                         // 000000009688: BF8C0F70
	global_atomic_cmpswap_x2 v[22:23], v12, v[22:25], s[16:17] offset:24 sc0 sc1// 00000000968C: DF858018 1610160C
	s_waitcnt vmcnt(0)                                         // 000000009694: BF8C0F70
	v_cmp_eq_u64_e32 vcc, v[22:23], v[24:25]                   // 000000009698: 7DD43116
	s_or_b64 s[18:19], vcc, s[18:19]                           // 00000000969C: 8792126A
	v_mov_b64_e32 v[24:25], v[22:23]                           // 0000000096A0: 7E307116
	s_andn2_b64 exec, exec, s[18:19]                           // 0000000096A4: 89FE127E
	s_cbranch_execnz 65520                                     // 0000000096A8: BF89FFF0 <__ockl_dm_alloc+0x2d6c>
	s_or_b64 exec, exec, s[22:23]                              // 0000000096AC: 87FE167E
	s_or_b64 exec, exec, s[14:15]                              // 0000000096B0: 87FE0E7E
	s_waitcnt vmcnt(0)                                         // 0000000096B4: BF8C0F70
	v_readfirstlane_b32 s16, v2                                // 0000000096B8: 7E200502
	v_readfirstlane_b32 s17, v3                                // 0000000096BC: 7E220503
	s_cmp_eq_u64 s[16:17], 0                                   // 0000000096C0: BF128010
	s_cbranch_scc1 368                                         // 0000000096C4: BF850170 <__ockl_dm_alloc+0x3388>
	s_mov_b64 s[14:15], exec                                   // 0000000096C8: BE8E017E
	v_mbcnt_lo_u32_b32 v2, exec_lo, 0                          // 0000000096CC: D28C0002 0001007E
	v_mbcnt_hi_u32_b32 v10, s15, v2                            // 0000000096D4: D28D000A 0002040F
	v_cmp_gt_u32_e32 vcc, s52, v10                             // 0000000096DC: 7D981434
	s_and_saveexec_b64 s[12:13], vcc                           // 0000000096E0: BE8C206A
	s_cbranch_execz 16                                         // 0000000096E4: BF880010 <__ockl_dm_alloc+0x2e28>
	s_bcnt1_i32_b64 s18, s[14:15]                              // 0000000096E8: BE920D0E
	v_lshlrev_b32_e32 v2, 3, v10                               // 0000000096EC: 24041483
	v_mov_b32_e32 v3, v12                                      // 0000000096F0: 7E06030C
	v_lshl_add_u64 v[2:3], s[16:17], 0, v[2:3]                 // 0000000096F4: D2080002 04090010
	s_lshl_b32 s20, s18, 3                                     // 0000000096FC: 8E148312
	s_mov_b64 s[14:15], 0                                      // 000000009700: BE8E0180
	v_add_u32_e32 v10, s18, v10                                // 000000009704: 68141412
	v_cmp_lt_u32_e32 vcc, s53, v10                             // 000000009708: 7D921435
	global_store_dwordx2 v[2:3], v[54:55], off                 // 00000000970C: DC748000 007F3602
	s_or_b64 s[14:15], vcc, s[14:15]                           // 000000009714: 878E0E6A
	v_lshl_add_u64 v[2:3], v[2:3], 0, s[20:21]                 // 000000009718: D2080002 00510102
	s_andn2_b64 exec, exec, s[14:15]                           // 000000009720: 89FE0E7E
	s_cbranch_execnz 65527                                     // 000000009724: BF89FFF7 <__ockl_dm_alloc+0x2e04>
	s_or_b64 exec, exec, s[12:13]                              // 000000009728: 87FE0C7E
	v_mov_b32_e32 v2, s34                                      // 00000000972C: 7E040222
	s_and_saveexec_b64 s[12:13], s[10:11]                      // 000000009730: BE8C200A
	s_cbranch_execz 2                                          // 000000009734: BF880002 <__ockl_dm_alloc+0x2e40>
	global_load_dword v2, v[38:39], off sc1                    // 000000009738: DE508000 027F0026
	s_or_b64 exec, exec, s[12:13]                              // 000000009740: 87FE0C7E
	s_waitcnt vmcnt(0)                                         // 000000009744: BF8C0F70
	v_readfirstlane_b32 s34, v2                                // 000000009748: 7E440502
	s_cmp_lg_u32 s34, 0x10100                                  // 00000000974C: BF07FF22 00010100
	s_mov_b64 s[12:13], -1                                     // 000000009754: BE8C01C1
	s_cbranch_scc0 32                                          // 000000009758: BF840020 <__ockl_dm_alloc+0x2edc>
	v_mov_b32_e32 v2, s31                                      // 00000000975C: 7E04021F
	s_and_saveexec_b64 s[12:13], s[10:11]                      // 000000009760: BE8C200A
	s_cbranch_execz 21                                         // 000000009764: BF880015 <__ockl_dm_alloc+0x2ebc>
	s_add_i32 s14, s34, 0xffffff00                             // 000000009768: 810EFF22 FFFFFF00
	s_lshr_b32 s14, s14, 8                                     // 000000009770: 8F0E880E
	v_mad_u64_u32 v[2:3], s[14:15], s14, 24, v[36:37]          // 000000009774: D1E80E02 0491300E
	v_mov_b32_e32 v10, s16                                     // 00000000977C: 7E140210
	v_mov_b32_e32 v11, s17                                     // 000000009780: 7E160211
	v_mov_b32_e32 v13, v12                                     // 000000009784: 7E1A030C
	global_atomic_cmpswap_x2 v[2:3], v[2:3], v[10:13], off sc0 // 000000009788: DD858000 027F0A02
	s_waitcnt vmcnt(0)                                         // 000000009790: BF8C0F70
	v_cmp_eq_u64_e32 vcc, 0, v[2:3]                            // 000000009794: 7DD40480
	v_mov_b32_e32 v2, s31                                      // 000000009798: 7E04021F
	s_and_saveexec_b64 s[14:15], vcc                           // 00000000979C: BE8E206A
	s_cbranch_execz 5                                          // 0000000097A0: BF880005 <__ockl_dm_alloc+0x2eb8>
	buffer_wbl2 sc1                                            // 0000000097A4: E0A08000 00000000
	global_atomic_add v[38:39], v52, off                       // 0000000097AC: DD088000 007F3426
	v_mov_b32_e32 v2, 0                                        // 0000000097B4: 7E040280
	s_or_b64 exec, exec, s[14:15]                              // 0000000097B8: 87FE0E7E
	s_or_b64 exec, exec, s[12:13]                              // 0000000097BC: 87FE0C7E
	v_readfirstlane_b32 s12, v2                                // 0000000097C0: 7E180502
	s_cmp_eq_u32 s12, 0                                        // 0000000097C4: BF06800C
	s_cbranch_scc1 6                                           // 0000000097C8: BF850006 <__ockl_dm_alloc+0x2ee4>
	s_mov_b64 s[14:15], 0                                      // 0000000097CC: BE8E0180
	s_mov_b32 s31, s12                                         // 0000000097D0: BE9F000C
	s_sleep 2                                                  // 0000000097D4: BF8E0002
	s_branch 3                                                 // 0000000097D8: BF820003 <__ockl_dm_alloc+0x2ee8>
	s_mov_b64 s[14:15], -1                                     // 0000000097DC: BE8E01C1
	s_branch 2                                                 // 0000000097E0: BF820002 <__ockl_dm_alloc+0x2eec>
	s_mov_b64 s[14:15], -1                                     // 0000000097E4: BE8E01C1
	s_mov_b64 s[12:13], 0                                      // 0000000097E8: BE8C0180
	s_and_b64 vcc, exec, s[14:15]                              // 0000000097EC: 86EA0E7E
	s_cbranch_vccz 65486                                       // 0000000097F0: BF86FFCE <__ockl_dm_alloc+0x2e2c>
	s_mov_b32 s14, 0                                           // 0000000097F4: BE8E0080
	s_and_b64 vcc, exec, s[12:13]                              // 0000000097F8: 86EA0C7E
	s_cbranch_vccz 289                                         // 0000000097FC: BF860121 <__ockl_dm_alloc+0x3384>
	s_and_saveexec_b64 s[12:13], s[10:11]                      // 000000009800: BE8C200A
	s_cbranch_execz 285                                        // 000000009804: BF88011D <__ockl_dm_alloc+0x337c>
	s_load_dwordx2 s[14:15], s[8:9], 0x50                      // 000000009808: C0060384 00000050
	v_readfirstlane_b32 s10, v102                              // 000000009810: 7E140566
	v_mov_b64_e32 v[2:3], 0                                    // 000000009814: 7E047080
	s_nop 0                                                    // 000000009818: BF800000
	v_cmp_eq_u32_e64 s[10:11], s10, v102                       // 00000000981C: D0CA000A 0002CC0A
	s_and_saveexec_b64 s[18:19], s[10:11]                      // 000000009824: BE92200A
	s_cbranch_execz 65                                         // 000000009828: BF880041 <__ockl_dm_alloc+0x3030>
	s_waitcnt lgkmcnt(0)                                       // 00000000982C: BF8CC07F
	global_load_dwordx2 v[24:25], v12, s[14:15] offset:24 sc0 sc1// 000000009830: DE558018 180E000C
	s_waitcnt vmcnt(0)                                         // 000000009838: BF8C0F70
	buffer_inv sc0 sc1                                         // 00000000983C: E0A4C000 00000000
	global_load_dwordx2 v[2:3], v12, s[14:15] offset:40        // 000000009844: DC548028 020E000C
	global_load_dwordx2 v[10:11], v12, s[14:15]                // 00000000984C: DC548000 0A0E000C
	s_waitcnt vmcnt(1)                                         // 000000009854: BF8C0F71
	v_and_b32_e32 v2, v2, v24                                  // 000000009858: 26043102
	v_and_b32_e32 v3, v3, v25                                  // 00000000985C: 26063303
	v_mul_lo_u32 v3, v3, 24                                    // 000000009860: D2850003 00013103
	v_mul_hi_u32 v13, v2, 24                                   // 000000009868: D286000D 00013102
	v_add_u32_e32 v3, v13, v3                                  // 000000009870: 6806070D
	v_mul_lo_u32 v2, v2, 24                                    // 000000009874: D2850002 00013102
	s_waitcnt vmcnt(0)                                         // 00000000987C: BF8C0F70
	v_lshl_add_u64 v[2:3], v[10:11], 0, v[2:3]                 // 000000009880: D2080002 0409010A
	global_load_dwordx2 v[22:23], v[2:3], off sc0 sc1          // 000000009888: DE558000 167F0002
	s_waitcnt vmcnt(0)                                         // 000000009890: BF8C0F70
	global_atomic_cmpswap_x2 v[2:3], v12, v[22:25], s[14:15] offset:24 sc0 sc1// 000000009894: DF858018 020E160C
	s_waitcnt vmcnt(0)                                         // 00000000989C: BF8C0F70
	buffer_inv sc0 sc1                                         // 0000000098A0: E0A4C000 00000000
	v_cmp_ne_u64_e32 vcc, v[2:3], v[24:25]                     // 0000000098A8: 7DDA3102
	s_and_saveexec_b64 s[22:23], vcc                           // 0000000098AC: BE96206A
	s_cbranch_execz 30                                         // 0000000098B0: BF88001E <__ockl_dm_alloc+0x302c>
	s_mov_b64 s[90:91], 0                                      // 0000000098B4: BEDA0180
	s_sleep 1                                                  // 0000000098B8: BF8E0001
	global_load_dwordx2 v[10:11], v12, s[14:15] offset:40      // 0000000098BC: DC548028 0A0E000C
	global_load_dwordx2 v[22:23], v12, s[14:15]                // 0000000098C4: DC548000 160E000C
	v_mov_b64_e32 v[24:25], v[2:3]                             // 0000000098CC: 7E307102
	s_waitcnt vmcnt(1)                                         // 0000000098D0: BF8C0F71
	v_and_b32_e32 v2, v10, v24                                 // 0000000098D4: 2604310A
	s_waitcnt vmcnt(0)                                         // 0000000098D8: BF8C0F70
	v_mad_u64_u32 v[2:3], s[92:93], v2, 24, v[22:23]           // 0000000098DC: D1E85C02 04593102
	v_and_b32_e32 v11, v11, v25                                // 0000000098E4: 2616330B
	v_mov_b32_e32 v10, v3                                      // 0000000098E8: 7E140303
	v_mad_u64_u32 v[10:11], s[92:93], v11, 24, v[10:11]        // 0000000098EC: D1E85C0A 0429310B
	v_mov_b32_e32 v3, v10                                      // 0000000098F4: 7E06030A
	global_load_dwordx2 v[22:23], v[2:3], off sc0 sc1          // 0000000098F8: DE558000 167F0002
	s_waitcnt vmcnt(0)                                         // 000000009900: BF8C0F70
	global_atomic_cmpswap_x2 v[2:3], v12, v[22:25], s[14:15] offset:24 sc0 sc1// 000000009904: DF858018 020E160C
	s_waitcnt vmcnt(0)                                         // 00000000990C: BF8C0F70
	buffer_inv sc0 sc1                                         // 000000009910: E0A4C000 00000000
	v_cmp_eq_u64_e32 vcc, v[2:3], v[24:25]                     // 000000009918: 7DD43102
	s_or_b64 s[90:91], vcc, s[90:91]                           // 00000000991C: 87DA5A6A
	s_andn2_b64 exec, exec, s[90:91]                           // 000000009920: 89FE5A7E
	s_cbranch_execnz 65508                                     // 000000009924: BF89FFE4 <__ockl_dm_alloc+0x2fb8>
	s_or_b64 exec, exec, s[90:91]                              // 000000009928: 87FE5A7E
	s_or_b64 exec, exec, s[22:23]                              // 00000000992C: 87FE167E
	s_or_b64 exec, exec, s[18:19]                              // 000000009930: 87FE127E
	s_waitcnt lgkmcnt(0)                                       // 000000009934: BF8CC07F
	global_load_dwordx2 v[10:11], v12, s[14:15] offset:40      // 000000009938: DC548028 0A0E000C
	global_load_dwordx4 v[22:25], v12, s[14:15]                // 000000009940: DC5C8000 160E000C
	v_readfirstlane_b32 s19, v3                                // 000000009948: 7E260503
	v_readfirstlane_b32 s18, v2                                // 00000000994C: 7E240502
	s_mov_b64 s[22:23], exec                                   // 000000009950: BE96017E
	s_waitcnt vmcnt(1)                                         // 000000009954: BF8C0F71
	v_readfirstlane_b32 s90, v10                               // 000000009958: 7EB4050A
	v_readfirstlane_b32 s91, v11                               // 00000000995C: 7EB6050B
	s_and_b64 s[90:91], s[90:91], s[18:19]                     // 000000009960: 86DA125A
	s_mul_i32 s20, s91, 24                                     // 000000009964: 9214985B
	s_mul_hi_u32 s92, s90, 24                                  // 000000009968: 965C985A
	s_add_i32 s93, s92, s20                                    // 00000000996C: 815D145C
	s_mul_i32 s92, s90, 24                                     // 000000009970: 925C985A
	s_waitcnt vmcnt(0)                                         // 000000009974: BF8C0F70
	v_lshl_add_u64 v[10:11], v[22:23], 0, s[92:93]             // 000000009978: D208000A 01710116
	s_and_saveexec_b64 s[92:93], s[10:11]                      // 000000009980: BEDC200A
	s_cbranch_execz 3                                          // 000000009984: BF880003 <__ockl_dm_alloc+0x3094>
	v_mov_b64_e32 v[2:3], s[22:23]                             // 000000009988: 7E047016
	global_store_dwordx4 v[10:11], v[2:5], off offset:8        // 00000000998C: DC7C8008 007F020A
	s_or_b64 exec, exec, s[92:93]                              // 000000009994: 87FE5C7E
	s_lshl_b64 s[22:23], s[90:91], 12                          // 000000009998: 8E968C5A
	v_lshl_add_u64 v[2:3], v[24:25], 0, s[22:23]               // 00000000999C: D2080002 00590118
	s_mov_b32 s22, s21                                         // 0000000099A4: BE960015
	s_mov_b32 s23, s21                                         // 0000000099A8: BE970015
	s_mov_b32 s20, s21                                         // 0000000099AC: BE940015
	v_mov_b64_e32 v[68:69], s[22:23]                           // 0000000099B0: 7E887016
	v_lshlrev_b32_e32 v13, 6, v102                             // 0000000099B4: 241ACC86
	v_mov_b64_e32 v[24:25], s[16:17]                           // 0000000099B8: 7E307010
	v_readfirstlane_b32 s16, v2                                // 0000000099BC: 7E200502
	v_readfirstlane_b32 s17, v3                                // 0000000099C0: 7E220503
	v_mov_b64_e32 v[66:67], s[20:21]                           // 0000000099C4: 7E847014
	s_nop 3                                                    // 0000000099C8: BF800003
	global_store_dwordx2 v13, v[24:25], s[16:17]               // 0000000099CC: DC748000 0010180D
	global_store_dwordx4 v13, v[66:69], s[16:17] offset:8      // 0000000099D4: DC7C8008 0010420D
	global_store_dwordx4 v13, v[66:69], s[16:17] offset:24     // 0000000099DC: DC7C8018 0010420D
	global_store_dwordx4 v13, v[66:69], s[16:17] offset:40     // 0000000099E4: DC7C8028 0010420D
	global_store_dwordx2 v13, v[54:55], s[16:17] offset:56     // 0000000099EC: DC748038 0010360D
	s_and_saveexec_b64 s[16:17], s[10:11]                      // 0000000099F4: BE90200A
	s_cbranch_execz 84                                         // 0000000099F8: BF880054 <__ockl_dm_alloc+0x324c>
	global_load_dwordx2 v[68:69], v12, s[14:15] offset:32 sc0 sc1// 0000000099FC: DE558020 440E000C
	global_load_dwordx2 v[2:3], v12, s[14:15] offset:40        // 000000009A04: DC548028 020E000C
	v_mov_b32_e32 v66, s18                                     // 000000009A0C: 7E840212
	v_mov_b32_e32 v67, s19                                     // 000000009A10: 7E860213
	s_waitcnt vmcnt(0)                                         // 000000009A14: BF8C0F70
	v_and_b32_e32 v2, s18, v2                                  // 000000009A18: 26040412
	v_and_b32_e32 v3, s19, v3                                  // 000000009A1C: 26060613
	v_mul_lo_u32 v3, v3, 24                                    // 000000009A20: D2850003 00013103
	v_mul_hi_u32 v13, v2, 24                                   // 000000009A28: D286000D 00013102
	v_mul_lo_u32 v2, v2, 24                                    // 000000009A30: D2850002 00013102
	v_add_u32_e32 v3, v13, v3                                  // 000000009A38: 6806070D
	v_lshl_add_u64 v[2:3], v[22:23], 0, v[2:3]                 // 000000009A3C: D2080002 04090116
	global_store_dwordx2 v[2:3], v[68:69], off                 // 000000009A44: DC748000 007F4402
	buffer_wbl2 sc0 sc1                                        // 000000009A4C: E0A0C000 00000000
	s_waitcnt vmcnt(0)                                         // 000000009A54: BF8C0F70
	global_atomic_cmpswap_x2 v[24:25], v12, v[66:69], s[14:15] offset:32 sc0 sc1// 000000009A58: DF858020 180E420C
	s_waitcnt vmcnt(0)                                         // 000000009A60: BF8C0F70
	v_cmp_ne_u64_e32 vcc, v[24:25], v[68:69]                   // 000000009A64: 7DDA8918
	s_and_saveexec_b64 s[22:23], vcc                           // 000000009A68: BE96206A
	s_cbranch_execz 17                                         // 000000009A6C: BF880011 <__ockl_dm_alloc+0x31b4>
	s_mov_b64 s[90:91], 0                                      // 000000009A70: BEDA0180
	s_sleep 1                                                  // 000000009A74: BF8E0001
	global_store_dwordx2 v[2:3], v[24:25], off                 // 000000009A78: DC748000 007F1802
	v_mov_b32_e32 v22, s18                                     // 000000009A80: 7E2C0212
	v_mov_b32_e32 v23, s19                                     // 000000009A84: 7E2E0213
	buffer_wbl2 sc0 sc1                                        // 000000009A88: E0A0C000 00000000
	s_waitcnt vmcnt(0)                                         // 000000009A90: BF8C0F70
	global_atomic_cmpswap_x2 v[22:23], v12, v[22:25], s[14:15] offset:32 sc0 sc1// 000000009A94: DF858020 160E160C
	s_waitcnt vmcnt(0)                                         // 000000009A9C: BF8C0F70
	v_cmp_eq_u64_e32 vcc, v[22:23], v[24:25]                   // 000000009AA0: 7DD43116
	s_or_b64 s[90:91], vcc, s[90:91]                           // 000000009AA4: 87DA5A6A
	v_mov_b64_e32 v[24:25], v[22:23]                           // 000000009AA8: 7E307116
	s_andn2_b64 exec, exec, s[90:91]                           // 000000009AAC: 89FE5A7E
	s_cbranch_execnz 65520                                     // 000000009AB0: BF89FFF0 <__ockl_dm_alloc+0x3174>
	s_or_b64 exec, exec, s[22:23]                              // 000000009AB4: 87FE167E
	global_load_dwordx2 v[2:3], v12, s[14:15] offset:16        // 000000009AB8: DC548010 020E000C
	s_mov_b64 s[90:91], exec                                   // 000000009AC0: BEDA017E
	v_mbcnt_lo_u32_b32 v13, s90, 0                             // 000000009AC4: D28C000D 0001005A
	v_mbcnt_hi_u32_b32 v13, s91, v13                           // 000000009ACC: D28D000D 00021A5B
	v_cmp_eq_u32_e32 vcc, 0, v13                               // 000000009AD4: 7D941A80
	s_and_saveexec_b64 s[22:23], vcc                           // 000000009AD8: BE96206A
	s_cbranch_execz 8                                          // 000000009ADC: BF880008 <__ockl_dm_alloc+0x3200>
	s_bcnt1_i32_b64 s20, s[90:91]                              // 000000009AE0: BE940D5A
	v_mov_b32_e32 v22, s20                                     // 000000009AE4: 7E2C0214
	v_mov_b32_e32 v23, v12                                     // 000000009AE8: 7E2E030C
	buffer_wbl2 sc0 sc1                                        // 000000009AEC: E0A0C000 00000000
	s_waitcnt vmcnt(0)                                         // 000000009AF4: BF8C0F70
	global_atomic_add_x2 v[2:3], v[22:23], off offset:8 sc1    // 000000009AF8: DF888008 007F1602
	s_or_b64 exec, exec, s[22:23]                              // 000000009B00: 87FE167E
	s_waitcnt vmcnt(0)                                         // 000000009B04: BF8C0F70
	global_load_dwordx2 v[22:23], v[2:3], off offset:16        // 000000009B08: DC548010 167F0002
	s_waitcnt vmcnt(0)                                         // 000000009B10: BF8C0F70
	v_cmp_eq_u64_e32 vcc, 0, v[22:23]                          // 000000009B14: 7DD42C80
	s_cbranch_vccnz 12                                         // 000000009B18: BF87000C <__ockl_dm_alloc+0x324c>
	global_load_dword v2, v[2:3], off offset:24                // 000000009B1C: DC508018 027F0002
	v_mov_b32_e32 v3, v12                                      // 000000009B24: 7E06030C
	s_waitcnt vmcnt(0)                                         // 000000009B28: BF8C0F70
	v_readfirstlane_b32 s20, v2                                // 000000009B2C: 7E280502
	s_and_b32 m0, s20, 0xffffff                                // 000000009B30: 867CFF14 00FFFFFF
	buffer_wbl2 sc0 sc1                                        // 000000009B38: E0A0C000 00000000
	global_store_dwordx2 v[22:23], v[2:3], off sc0 sc1         // 000000009B40: DE758000 007F0216
	s_sendmsg sendmsg(MSG_INTERRUPT)                           // 000000009B48: BF900001
	s_or_b64 exec, exec, s[16:17]                              // 000000009B4C: 87FE107E
	v_mov_b32_e32 v2, 1                                        // 000000009B50: 7E040281
	s_and_saveexec_b64 s[16:17], s[10:11]                      // 000000009B54: BE90200A
	s_cbranch_execz 6                                          // 000000009B58: BF880006 <__ockl_dm_alloc+0x3274>
	global_load_dword v2, v[10:11], off offset:20 sc0 sc1      // 000000009B5C: DE518014 027F000A
	s_waitcnt vmcnt(0)                                         // 000000009B64: BF8C0F70
	buffer_inv sc0 sc1                                         // 000000009B68: E0A4C000 00000000
	v_and_b32_e32 v2, 1, v2                                    // 000000009B70: 26040481
	s_or_b64 exec, exec, s[16:17]                              // 000000009B74: 87FE107E
	v_readfirstlane_b32 s16, v2                                // 000000009B78: 7E200502
	s_cmp_eq_u32 s16, 0                                        // 000000009B7C: BF068010
	s_cbranch_scc1 3                                           // 000000009B80: BF850003 <__ockl_dm_alloc+0x3290>
	s_mov_b64 s[16:17], 0                                      // 000000009B84: BE900180
	s_sleep 1                                                  // 000000009B88: BF8E0001
	s_branch 1                                                 // 000000009B8C: BF820001 <__ockl_dm_alloc+0x3294>
	s_mov_b64 s[16:17], -1                                     // 000000009B90: BE9001C1
	s_andn2_b64 vcc, exec, s[16:17]                            // 000000009B94: 89EA107E
	s_cbranch_vccnz 65517                                      // 000000009B98: BF87FFED <__ockl_dm_alloc+0x3250>
	s_and_b64 exec, exec, s[10:11]                             // 000000009B9C: 86FE0A7E
	s_cbranch_execz 54                                         // 000000009BA0: BF880036 <__ockl_dm_alloc+0x337c>
	global_load_dwordx2 v[2:3], v12, s[14:15] offset:40        // 000000009BA4: DC548028 020E000C
	global_load_dwordx2 v[68:69], v12, s[14:15] offset:24 sc0 sc1// 000000009BAC: DE558018 440E000C
	global_load_dwordx2 v[10:11], v12, s[14:15]                // 000000009BB4: DC548000 0A0E000C
	s_waitcnt vmcnt(2)                                         // 000000009BBC: BF8C0F72
	v_readfirstlane_b32 s16, v2                                // 000000009BC0: 7E200502
	v_readfirstlane_b32 s17, v3                                // 000000009BC4: 7E220503
	s_add_u32 s20, s16, 1                                      // 000000009BC8: 80148110
	s_addc_u32 s22, s17, 0                                     // 000000009BCC: 82168011
	s_add_u32 s10, s20, s18                                    // 000000009BD0: 800A1214
	s_addc_u32 s11, s22, s19                                   // 000000009BD4: 820B1316
	s_cmp_eq_u64 s[10:11], 0                                   // 000000009BD8: BF12800A
	s_cselect_b32 s11, s22, s11                                // 000000009BDC: 850B0B16
	s_cselect_b32 s10, s20, s10                                // 000000009BE0: 850A0A14
	s_and_b64 s[16:17], s[10:11], s[16:17]                     // 000000009BE4: 8690100A
	s_mul_i32 s17, s17, 24                                     // 000000009BE8: 92119811
	s_mul_hi_u32 s18, s16, 24                                  // 000000009BEC: 96129810
	s_mul_i32 s16, s16, 24                                     // 000000009BF0: 92109810
	s_add_i32 s17, s18, s17                                    // 000000009BF4: 81111112
	s_waitcnt vmcnt(0)                                         // 000000009BF8: BF8C0F70
	v_lshl_add_u64 v[2:3], v[10:11], 0, s[16:17]               // 000000009BFC: D2080002 0041010A
	v_mov_b32_e32 v66, s10                                     // 000000009C04: 7E84020A
	global_store_dwordx2 v[2:3], v[68:69], off                 // 000000009C08: DC748000 007F4402
	v_mov_b32_e32 v67, s11                                     // 000000009C10: 7E86020B
	buffer_wbl2 sc0 sc1                                        // 000000009C14: E0A0C000 00000000
	s_waitcnt vmcnt(0)                                         // 000000009C1C: BF8C0F70
	global_atomic_cmpswap_x2 v[24:25], v12, v[66:69], s[14:15] offset:24 sc0 sc1// 000000009C20: DF858018 180E420C
	s_waitcnt vmcnt(0)                                         // 000000009C28: BF8C0F70
	v_cmp_ne_u64_e32 vcc, v[24:25], v[68:69]                   // 000000009C2C: 7DDA8918
	s_and_b64 exec, exec, vcc                                  // 000000009C30: 86FE6A7E
	s_cbranch_execz 17                                         // 000000009C34: BF880011 <__ockl_dm_alloc+0x337c>
	s_mov_b64 s[16:17], 0                                      // 000000009C38: BE900180
	s_sleep 1                                                  // 000000009C3C: BF8E0001
	global_store_dwordx2 v[2:3], v[24:25], off                 // 000000009C40: DC748000 007F1802
	v_mov_b32_e32 v22, s10                                     // 000000009C48: 7E2C020A
	v_mov_b32_e32 v23, s11                                     // 000000009C4C: 7E2E020B
	buffer_wbl2 sc0 sc1                                        // 000000009C50: E0A0C000 00000000
	s_waitcnt vmcnt(0)                                         // 000000009C58: BF8C0F70
	global_atomic_cmpswap_x2 v[10:11], v12, v[22:25], s[14:15] offset:24 sc0 sc1// 000000009C5C: DF858018 0A0E160C
	s_waitcnt vmcnt(0)                                         // 000000009C64: BF8C0F70
	v_cmp_eq_u64_e32 vcc, v[10:11], v[24:25]                   // 000000009C68: 7DD4310A
	s_or_b64 s[16:17], vcc, s[16:17]                           // 000000009C6C: 8790106A
	v_mov_b64_e32 v[24:25], v[10:11]                           // 000000009C70: 7E30710A
	s_andn2_b64 exec, exec, s[16:17]                           // 000000009C74: 89FE107E
	s_cbranch_execnz 65520                                     // 000000009C78: BF89FFF0 <__ockl_dm_alloc+0x333c>
	s_or_b64 exec, exec, s[12:13]                              // 000000009C7C: 87FE0C7E
	s_mov_b32 s14, s31                                         // 000000009C80: BE8E001F
	s_mov_b32 s31, s14                                         // 000000009C84: BE9F000E
	s_mov_b32 s18, s31                                         // 000000009C88: BE92001F
	s_cmp_eq_u32 s18, 0                                        // 000000009C8C: BF068012
	s_cselect_b64 s[10:11], -1, 0                              // 000000009C90: 858A80C1
	s_and_b64 vcc, exec, s[10:11]                              // 000000009C94: 86EA0A7E
	s_cbranch_vccnz 121                                        // 000000009C98: BF870079 <__ockl_dm_alloc+0x3580>
	v_mbcnt_lo_u32_b32 v2, exec_lo, 0                          // 000000009C9C: D28C0002 0001007E
	v_mbcnt_hi_u32_b32 v2, exec_hi, v2                         // 000000009CA4: D28D0002 0002047F
	v_cmp_eq_u32_e32 vcc, 0, v2                                // 000000009CAC: 7D940480
	s_and_saveexec_b64 s[12:13], vcc                           // 000000009CB0: BE8C206A
	s_cbranch_execz 103                                        // 000000009CB4: BF880067 <__ockl_dm_alloc+0x3554>
	global_load_dwordx2 v[2:3], v[48:49], off sc1              // 000000009CB8: DE548000 027F0030
	s_memrealtime s[14:15]                                     // 000000009CC0: C0940380 00000000
	s_waitcnt lgkmcnt(0)                                       // 000000009CC8: BF8CC07F
	v_mov_b32_e32 v10, s15                                     // 000000009CCC: 7E14020F
	s_waitcnt vmcnt(0)                                         // 000000009CD0: BF8C0F70
	v_sub_co_u32_e32 v2, vcc, s14, v2                          // 000000009CD4: 3404040E
	s_nop 1                                                    // 000000009CD8: BF800001
	v_subb_co_u32_e32 v3, vcc, v10, v3, vcc                    // 000000009CDC: 3A06070A
	v_cmp_gt_u64_e32 vcc, s[62:63], v[2:3]                     // 000000009CE0: 7DD8043E
	s_and_b64 exec, exec, vcc                                  // 000000009CE4: 86FE6A7E
	s_cbranch_execz 90                                         // 000000009CE8: BF88005A <__ockl_dm_alloc+0x3554>
	s_memrealtime s[16:17]                                     // 000000009CEC: C0940400 00000000
	v_readfirstlane_b32 s14, v2                                // 000000009CF4: 7E1C0502
	s_sub_i32 s14, 0x7530, s14                                 // 000000009CF8: 818E0EFF 00007530
	s_waitcnt lgkmcnt(0)                                       // 000000009D00: BF8CC07F
	s_add_u32 s14, s14, s16                                    // 000000009D04: 800E100E
	s_addc_u32 s15, 0, s17                                     // 000000009D08: 820F1180
	s_add_u32 s22, s16, 0x659                                  // 000000009D0C: 8016FF10 00000659
	s_addc_u32 s23, 0, s17                                     // 000000009D14: 82171180
	v_mov_b64_e32 v[2:3], s[22:23]                             // 000000009D18: 7E047016
	v_cmp_le_u64_e32 vcc, s[14:15], v[2:3]                     // 000000009D1C: 7DD6040E
	s_cbranch_vccnz 11                                         // 000000009D20: BF87000B <__ockl_dm_alloc+0x3450>
	s_sleep 0x7f                                               // 000000009D24: BF8E007F
	s_memrealtime s[16:17]                                     // 000000009D28: C0940400 00000000
	s_waitcnt lgkmcnt(0)                                       // 000000009D30: BF8CC07F
	s_add_u32 s22, s16, 0x659                                  // 000000009D34: 8016FF10 00000659
	s_addc_u32 s23, s17, 0                                     // 000000009D3C: 82178011
	s_branch 65525                                             // 000000009D40: BF82FFF5 <__ockl_dm_alloc+0x3418>
	s_sleep 63                                                 // 000000009D44: BF8E003F
	s_memrealtime s[16:17]                                     // 000000009D48: C0940400 00000000
	s_waitcnt lgkmcnt(0)                                       // 000000009D50: BF8CC07F
	s_add_u32 s22, s16, 0x326                                  // 000000009D54: 8016FF10 00000326
	s_addc_u32 s23, s17, 0                                     // 000000009D5C: 82178011
	v_mov_b64_e32 v[2:3], s[22:23]                             // 000000009D60: 7E047016
	v_cmp_le_u64_e32 vcc, s[14:15], v[2:3]                     // 000000009D64: 7DD6040E
	s_cbranch_vccz 65526                                       // 000000009D68: BF86FFF6 <__ockl_dm_alloc+0x3444>
	s_add_u32 s22, s16, 0x18c                                  // 000000009D6C: 8016FF10 0000018C
	s_addc_u32 s23, s17, 0                                     // 000000009D74: 82178011
	v_mov_b64_e32 v[2:3], s[22:23]                             // 000000009D78: 7E047016
	v_cmp_le_u64_e32 vcc, s[14:15], v[2:3]                     // 000000009D7C: 7DD6040E
	s_cbranch_vccnz 14                                         // 000000009D80: BF87000E <__ockl_dm_alloc+0x34bc>
	s_sleep 31                                                 // 000000009D84: BF8E001F
	s_memrealtime s[16:17]                                     // 000000009D88: C0940400 00000000
	s_waitcnt lgkmcnt(0)                                       // 000000009D90: BF8CC07F
	s_add_u32 s22, s16, 0x18c                                  // 000000009D94: 8016FF10 0000018C
	s_addc_u32 s23, s17, 0                                     // 000000009D9C: 82178011
	v_mov_b64_e32 v[2:3], s[22:23]                             // 000000009DA0: 7E047016
	v_cmp_gt_u64_e32 vcc, s[14:15], v[2:3]                     // 000000009DA4: 7DD8040E
	s_cbranch_vccnz 65526                                      // 000000009DA8: BF87FFF6 <__ockl_dm_alloc+0x3484>
	s_branch 3                                                 // 000000009DAC: BF820003 <__ockl_dm_alloc+0x34bc>
	s_sleep 15                                                 // 000000009DB0: BF8E000F
	s_memrealtime s[16:17]                                     // 000000009DB4: C0940400 00000000
	s_waitcnt lgkmcnt(0)                                       // 000000009DBC: BF8CC07F
	s_add_u32 s22, s16, 0xc0                                   // 000000009DC0: 8016FF10 000000C0
	s_addc_u32 s23, s17, 0                                     // 000000009DC8: 82178011
	v_mov_b64_e32 v[2:3], s[22:23]                             // 000000009DCC: 7E047016
	v_cmp_le_u64_e32 vcc, s[14:15], v[2:3]                     // 000000009DD0: 7DD6040E
	s_cbranch_vccz 65526                                       // 000000009DD4: BF86FFF6 <__ockl_dm_alloc+0x34b0>
	s_branch 3                                                 // 000000009DD8: BF820003 <__ockl_dm_alloc+0x34e8>
	s_sleep 7                                                  // 000000009DDC: BF8E0007
	s_memrealtime s[16:17]                                     // 000000009DE0: C0940400 00000000
	s_waitcnt lgkmcnt(0)                                       // 000000009DE8: BF8CC07F
	s_add_u32 s22, s16, 0x59                                   // 000000009DEC: 8016FF10 00000059
	s_addc_u32 s23, s17, 0                                     // 000000009DF4: 82178011
	v_mov_b64_e32 v[2:3], s[22:23]                             // 000000009DF8: 7E047016
	v_cmp_le_u64_e32 vcc, s[14:15], v[2:3]                     // 000000009DFC: 7DD6040E
	s_cbranch_vccz 65526                                       // 000000009E00: BF86FFF6 <__ockl_dm_alloc+0x34dc>
	s_branch 3                                                 // 000000009E04: BF820003 <__ockl_dm_alloc+0x3514>
	s_sleep 3                                                  // 000000009E08: BF8E0003
	s_memrealtime s[16:17]                                     // 000000009E0C: C0940400 00000000
	s_waitcnt lgkmcnt(0)                                       // 000000009E14: BF8CC07F
	s_add_u32 s22, s16, 38                                     // 000000009E18: 8016A610
	s_addc_u32 s23, s17, 0                                     // 000000009E1C: 82178011
	v_mov_b64_e32 v[2:3], s[22:23]                             // 000000009E20: 7E047016
	v_cmp_le_u64_e32 vcc, s[14:15], v[2:3]                     // 000000009E24: 7DD6040E
	s_cbranch_vccz 65527                                       // 000000009E28: BF86FFF7 <__ockl_dm_alloc+0x3508>
	v_mov_b64_e32 v[2:3], s[16:17]                             // 000000009E2C: 7E047010
	v_cmp_le_u64_e32 vcc, s[14:15], v[2:3]                     // 000000009E30: 7DD6040E
	s_cbranch_vccnz 7                                          // 000000009E34: BF870007 <__ockl_dm_alloc+0x3554>
	s_sleep 1                                                  // 000000009E38: BF8E0001
	s_memrealtime s[16:17]                                     // 000000009E3C: C0940400 00000000
	s_waitcnt lgkmcnt(0)                                       // 000000009E44: BF8CC07F
	v_mov_b64_e32 v[2:3], s[16:17]                             // 000000009E48: 7E047010
	v_cmp_gt_u64_e32 vcc, s[14:15], v[2:3]                     // 000000009E4C: 7DD8040E
	s_cbranch_vccnz 65529                                      // 000000009E50: BF87FFF9 <__ockl_dm_alloc+0x3538>
	s_or_b64 exec, exec, s[12:13]                              // 000000009E54: 87FE0C7E
	s_cmp_lg_u32 s18, 2                                        // 000000009E58: BF078212
	s_cselect_b64 s[12:13], -1, 0                              // 000000009E5C: 858C80C1
	v_cndmask_b32_e64 v26, 0, 1, s[12:13]                      // 000000009E60: D100001A 00310280
	v_mov_b32_e32 v27, s21                                     // 000000009E68: 7E360215
	s_branch 4                                                 // 000000009E6C: BF820004 <__ockl_dm_alloc+0x3580>
	s_mov_b64 s[14:15], 0                                      // 000000009E70: BE8E0180
	v_mov_b64_e32 v[26:27], 0                                  // 000000009E74: 7E347080
	s_branch 38                                                // 000000009E78: BF820026 <__ockl_dm_alloc+0x3614>
	s_mov_b64 s[10:11], -1                                     // 000000009E7C: BE8A01C1
	s_mov_b64 s[14:15], 0                                      // 000000009E80: BE8E0180
	s_and_b64 vcc, exec, s[10:11]                              // 000000009E84: 86EA0A7E
	s_cbranch_vccz 34                                          // 000000009E88: BF860022 <__ockl_dm_alloc+0x3614>
	v_mov_b32_e32 v2, 1                                        // 000000009E8C: 7E040281
	s_and_saveexec_b64 s[10:11], s[6:7]                        // 000000009E90: BE8A2006
	s_cbranch_execz 24                                         // 000000009E94: BF880018 <__ockl_dm_alloc+0x35f8>
	global_load_dwordx2 v[24:25], v[50:51], off sc1            // 000000009E98: DE548000 187F0032
	s_memrealtime s[14:15]                                     // 000000009EA0: C0940380 00000000
	s_waitcnt lgkmcnt(0)                                       // 000000009EA8: BF8CC07F
	v_mov_b32_e32 v3, s15                                      // 000000009EAC: 7E06020F
	s_waitcnt vmcnt(0)                                         // 000000009EB0: BF8C0F70
	v_sub_co_u32_e32 v2, vcc, s14, v24                         // 000000009EB4: 3404300E
	s_nop 1                                                    // 000000009EB8: BF800001
	v_subb_co_u32_e32 v3, vcc, v3, v25, vcc                    // 000000009EBC: 3A063303
	v_cmp_lt_u64_e32 vcc, s[72:73], v[2:3]                     // 000000009EC0: 7DD20448
	v_mov_b32_e32 v2, 1                                        // 000000009EC4: 7E040281
	s_and_saveexec_b64 s[12:13], vcc                           // 000000009EC8: BE8C206A
	s_cbranch_execz 9                                          // 000000009ECC: BF880009 <__ockl_dm_alloc+0x35f4>
	v_mov_b32_e32 v22, s14                                     // 000000009ED0: 7E2C020E
	v_mov_b32_e32 v23, s15                                     // 000000009ED4: 7E2E020F
	global_atomic_cmpswap_x2 v[2:3], v[50:51], v[22:25], off sc0// 000000009ED8: DD858000 027F1632
	s_waitcnt vmcnt(0)                                         // 000000009EE0: BF8C0F70
	v_cmp_ne_u64_e32 vcc, v[2:3], v[24:25]                     // 000000009EE4: 7DDA3102
	s_nop 1                                                    // 000000009EE8: BF800001
	v_cndmask_b32_e64 v2, 0, 1, vcc                            // 000000009EEC: D1000002 01A90280
	s_or_b64 exec, exec, s[12:13]                              // 000000009EF4: 87FE0C7E
	s_or_b64 exec, exec, s[10:11]                              // 000000009EF8: 87FE0A7E
	v_readfirstlane_b32 s20, v2                                // 000000009EFC: 7E280502
	s_mov_b64 s[14:15], 0                                      // 000000009F00: BE8E0180
	s_cmp_lg_u64 s[20:21], 0                                   // 000000009F04: BF138014
	v_mov_b64_e32 v[10:11], s[20:21]                           // 000000009F08: 7E147014
	s_cbranch_scc0 5                                           // 000000009F0C: BF840005 <__ockl_dm_alloc+0x3624>
	v_mov_b64_e32 v[26:27], v[10:11]                           // 000000009F10: 7E34710A
	s_xor_b64 s[10:11], s[14:15], -1                           // 000000009F14: 888AC10E
	s_andn2_b64 vcc, exec, s[10:11]                            // 000000009F18: 89EA0A7E
	s_cbranch_vccnz 64629                                      // 000000009F1C: BF87FC75 <__ockl_dm_alloc+0x27f4>
	s_branch 830                                               // 000000009F20: BF82033E <__ockl_dm_alloc+0x431c>
	v_mov_b64_e32 v[10:11], 0                                  // 000000009F24: 7E147080
	v_mov_b64_e32 v[2:3], 0                                    // 000000009F28: 7E047080
	s_and_saveexec_b64 s[12:13], s[6:7]                        // 000000009F2C: BE8C2006
	s_cbranch_execz 324                                        // 000000009F30: BF880144 <__ockl_dm_alloc+0x3b44>
	global_load_dwordx2 v[2:3], v12, s[56:57] sc1              // 000000009F34: DE548000 0238000C
	global_load_dwordx2 v[22:23], v12, s[58:59]                // 000000009F3C: DC548000 163A000C
	s_mov_b64 s[10:11], -1                                     // 000000009F44: BE8A01C1
	s_waitcnt vmcnt(0)                                         // 000000009F48: BF8C0F70
	v_cmp_ge_u64_e32 vcc, v[2:3], v[22:23]                     // 000000009F4C: 7DDC2D02
	s_cbranch_vccnz 25                                         // 000000009F50: BF870019 <__ockl_dm_alloc+0x36b8>
	s_mov_b64 s[14:15], exec                                   // 000000009F54: BE8E017E
	v_mbcnt_lo_u32_b32 v2, s14, 0                              // 000000009F58: D28C0002 0001000E
	v_mbcnt_hi_u32_b32 v13, s15, v2                            // 000000009F60: D28D000D 0002040F
	v_cmp_eq_u32_e32 vcc, 0, v13                               // 000000009F68: 7D941A80
	s_and_saveexec_b64 s[10:11], vcc                           // 000000009F6C: BE8A206A
	s_cbranch_execz 6                                          // 000000009F70: BF880006 <__ockl_dm_alloc+0x368c>
	s_bcnt1_i32_b64 s14, s[14:15]                              // 000000009F74: BE8E0D0E
	s_lshl_b32 s14, s14, 21                                    // 000000009F78: 8E0E950E
	v_mov_b32_e32 v2, s14                                      // 000000009F7C: 7E04020E
	v_mov_b32_e32 v3, v12                                      // 000000009F80: 7E06030C
	global_atomic_add_x2 v[2:3], v12, v[2:3], s[56:57] sc0     // 000000009F84: DD898000 0238020C
	s_or_b64 exec, exec, s[10:11]                              // 000000009F8C: 87FE0A7E
	s_waitcnt vmcnt(0)                                         // 000000009F90: BF8C0F70
	v_readfirstlane_b32 s10, v3                                // 000000009F94: 7E140503
	v_readfirstlane_b32 s11, v2                                // 000000009F98: 7E160502
	s_nop 0                                                    // 000000009F9C: BF800000
	v_mov_b32_e32 v3, s10                                      // 000000009FA0: 7E06020A
	v_mov_b32_e32 v2, s11                                      // 000000009FA4: 7E04020B
	v_mad_u64_u32 v[2:3], s[10:11], v13, s54, v[2:3]           // 000000009FA8: D1E80A02 04086D0D
	v_cmp_ge_u64_e64 s[10:11], v[2:3], v[22:23]                // 000000009FB0: D0EE000A 00022D02
	s_and_saveexec_b64 s[14:15], s[10:11]                      // 000000009FB8: BE8E200A
	s_cbranch_execz 288                                        // 000000009FBC: BF880120 <__ockl_dm_alloc+0x3b40>
	s_load_dwordx2 s[16:17], s[8:9], 0x50                      // 000000009FC0: C0060404 00000050
	v_readfirstlane_b32 s10, v102                              // 000000009FC8: 7E140566
	v_mov_b64_e32 v[2:3], 0                                    // 000000009FCC: 7E047080
	s_nop 0                                                    // 000000009FD0: BF800000
	v_cmp_eq_u32_e64 s[10:11], s10, v102                       // 000000009FD4: D0CA000A 0002CC0A
	s_and_saveexec_b64 s[18:19], s[10:11]                      // 000000009FDC: BE92200A
	s_cbranch_execz 65                                         // 000000009FE0: BF880041 <__ockl_dm_alloc+0x37e8>
	s_waitcnt lgkmcnt(0)                                       // 000000009FE4: BF8CC07F
	global_load_dwordx2 v[24:25], v12, s[16:17] offset:24 sc0 sc1// 000000009FE8: DE558018 1810000C
	s_waitcnt vmcnt(0)                                         // 000000009FF0: BF8C0F70
	buffer_inv sc0 sc1                                         // 000000009FF4: E0A4C000 00000000
	global_load_dwordx2 v[2:3], v12, s[16:17] offset:40        // 000000009FFC: DC548028 0210000C
	global_load_dwordx2 v[22:23], v12, s[16:17]                // 00000000A004: DC548000 1610000C
	s_waitcnt vmcnt(1)                                         // 00000000A00C: BF8C0F71
	v_and_b32_e32 v2, v2, v24                                  // 00000000A010: 26043102
	v_and_b32_e32 v3, v3, v25                                  // 00000000A014: 26063303
	v_mul_lo_u32 v3, v3, 24                                    // 00000000A018: D2850003 00013103
	v_mul_hi_u32 v13, v2, 24                                   // 00000000A020: D286000D 00013102
	v_add_u32_e32 v3, v13, v3                                  // 00000000A028: 6806070D
	v_mul_lo_u32 v2, v2, 24                                    // 00000000A02C: D2850002 00013102
	s_waitcnt vmcnt(0)                                         // 00000000A034: BF8C0F70
	v_lshl_add_u64 v[2:3], v[22:23], 0, v[2:3]                 // 00000000A038: D2080002 04090116
	global_load_dwordx2 v[22:23], v[2:3], off sc0 sc1          // 00000000A040: DE558000 167F0002
	s_waitcnt vmcnt(0)                                         // 00000000A048: BF8C0F70
	global_atomic_cmpswap_x2 v[2:3], v12, v[22:25], s[16:17] offset:24 sc0 sc1// 00000000A04C: DF858018 0210160C
	s_waitcnt vmcnt(0)                                         // 00000000A054: BF8C0F70
	buffer_inv sc0 sc1                                         // 00000000A058: E0A4C000 00000000
	v_cmp_ne_u64_e32 vcc, v[2:3], v[24:25]                     // 00000000A060: 7DDA3102
	s_and_saveexec_b64 s[22:23], vcc                           // 00000000A064: BE96206A
	s_cbranch_execz 30                                         // 00000000A068: BF88001E <__ockl_dm_alloc+0x37e4>
	s_mov_b64 s[90:91], 0                                      // 00000000A06C: BEDA0180
	s_sleep 1                                                  // 00000000A070: BF8E0001
	global_load_dwordx2 v[22:23], v12, s[16:17] offset:40      // 00000000A074: DC548028 1610000C
	global_load_dwordx2 v[28:29], v12, s[16:17]                // 00000000A07C: DC548000 1C10000C
	v_mov_b64_e32 v[24:25], v[2:3]                             // 00000000A084: 7E307102
	s_waitcnt vmcnt(1)                                         // 00000000A088: BF8C0F71
	v_and_b32_e32 v2, v22, v24                                 // 00000000A08C: 26043116
	s_waitcnt vmcnt(0)                                         // 00000000A090: BF8C0F70
	v_mad_u64_u32 v[2:3], s[92:93], v2, 24, v[28:29]           // 00000000A094: D1E85C02 04713102
	v_and_b32_e32 v13, v23, v25                                // 00000000A09C: 261A3317
	v_mov_b32_e32 v22, v3                                      // 00000000A0A0: 7E2C0303
	v_mad_u64_u32 v[22:23], s[92:93], v13, 24, v[22:23]        // 00000000A0A4: D1E85C16 0459310D
	v_mov_b32_e32 v3, v22                                      // 00000000A0AC: 7E060316
	global_load_dwordx2 v[22:23], v[2:3], off sc0 sc1          // 00000000A0B0: DE558000 167F0002
	s_waitcnt vmcnt(0)                                         // 00000000A0B8: BF8C0F70
	global_atomic_cmpswap_x2 v[2:3], v12, v[22:25], s[16:17] offset:24 sc0 sc1// 00000000A0BC: DF858018 0210160C
	s_waitcnt vmcnt(0)                                         // 00000000A0C4: BF8C0F70
	buffer_inv sc0 sc1                                         // 00000000A0C8: E0A4C000 00000000
	v_cmp_eq_u64_e32 vcc, v[2:3], v[24:25]                     // 00000000A0D0: 7DD43102
	s_or_b64 s[90:91], vcc, s[90:91]                           // 00000000A0D4: 87DA5A6A
	s_andn2_b64 exec, exec, s[90:91]                           // 00000000A0D8: 89FE5A7E
	s_cbranch_execnz 65508                                     // 00000000A0DC: BF89FFE4 <__ockl_dm_alloc+0x3770>
	s_or_b64 exec, exec, s[90:91]                              // 00000000A0E0: 87FE5A7E
	s_or_b64 exec, exec, s[22:23]                              // 00000000A0E4: 87FE167E
	s_or_b64 exec, exec, s[18:19]                              // 00000000A0E8: 87FE127E
	s_waitcnt lgkmcnt(0)                                       // 00000000A0EC: BF8CC07F
	global_load_dwordx2 v[28:29], v12, s[16:17] offset:40      // 00000000A0F0: DC548028 1C10000C
	global_load_dwordx4 v[22:25], v12, s[16:17]                // 00000000A0F8: DC5C8000 1610000C
	v_readfirstlane_b32 s19, v3                                // 00000000A100: 7E260503
	v_readfirstlane_b32 s18, v2                                // 00000000A104: 7E240502
	s_mov_b64 s[22:23], exec                                   // 00000000A108: BE96017E
	s_waitcnt vmcnt(1)                                         // 00000000A10C: BF8C0F71
	v_readfirstlane_b32 s90, v28                               // 00000000A110: 7EB4051C
	v_readfirstlane_b32 s91, v29                               // 00000000A114: 7EB6051D
	s_and_b64 s[90:91], s[90:91], s[18:19]                     // 00000000A118: 86DA125A
	s_mul_i32 s20, s91, 24                                     // 00000000A11C: 9214985B
	s_mul_hi_u32 s92, s90, 24                                  // 00000000A120: 965C985A
	s_add_i32 s93, s92, s20                                    // 00000000A124: 815D145C
	s_mul_i32 s92, s90, 24                                     // 00000000A128: 925C985A
	s_waitcnt vmcnt(0)                                         // 00000000A12C: BF8C0F70
	v_lshl_add_u64 v[28:29], v[22:23], 0, s[92:93]             // 00000000A130: D208001C 01710116
	s_and_saveexec_b64 s[92:93], s[10:11]                      // 00000000A138: BEDC200A
	s_cbranch_execz 3                                          // 00000000A13C: BF880003 <__ockl_dm_alloc+0x384c>
	v_mov_b64_e32 v[2:3], s[22:23]                             // 00000000A140: 7E047016
	global_store_dwordx4 v[28:29], v[2:5], off offset:8        // 00000000A144: DC7C8008 007F021C
	s_or_b64 exec, exec, s[92:93]                              // 00000000A14C: 87FE5C7E
	s_lshl_b64 s[22:23], s[90:91], 12                          // 00000000A150: 8E968C5A
	v_lshl_add_u64 v[2:3], v[24:25], 0, s[22:23]               // 00000000A154: D2080002 00590118
	s_mov_b32 s22, s21                                         // 00000000A15C: BE960015
	s_mov_b32 s23, s21                                         // 00000000A160: BE970015
	s_mov_b32 s20, s21                                         // 00000000A164: BE940015
	v_mov_b64_e32 v[82:83], s[22:23]                           // 00000000A168: 7EA47016
	v_lshlrev_b32_e32 v66, 6, v102                             // 00000000A16C: 2484CC86
	v_readfirstlane_b32 s90, v2                                // 00000000A170: 7EB40502
	v_readfirstlane_b32 s91, v3                                // 00000000A174: 7EB60503
	v_mov_b64_e32 v[80:81], s[20:21]                           // 00000000A178: 7EA07014
	s_nop 3                                                    // 00000000A17C: BF800003
	global_store_dwordx4 v66, v[18:21], s[90:91]               // 00000000A180: DC7C8000 005A1242
	global_store_dwordx4 v66, v[80:83], s[90:91] offset:16     // 00000000A188: DC7C8010 005A5042
	global_store_dwordx4 v66, v[80:83], s[90:91] offset:32     // 00000000A190: DC7C8020 005A5042
	global_store_dwordx4 v66, v[80:83], s[90:91] offset:48     // 00000000A198: DC7C8030 005A5042
	s_and_saveexec_b64 s[22:23], s[10:11]                      // 00000000A1A0: BE96200A
	s_cbranch_execz 84                                         // 00000000A1A4: BF880054 <__ockl_dm_alloc+0x39f8>
	global_load_dwordx2 v[82:83], v12, s[16:17] offset:32 sc0 sc1// 00000000A1A8: DE558020 5210000C
	global_load_dwordx2 v[24:25], v12, s[16:17] offset:40      // 00000000A1B0: DC548028 1810000C
	v_mov_b32_e32 v80, s18                                     // 00000000A1B8: 7EA00212
	v_mov_b32_e32 v81, s19                                     // 00000000A1BC: 7EA20213
	s_waitcnt vmcnt(0)                                         // 00000000A1C0: BF8C0F70
	v_and_b32_e32 v13, s18, v24                                // 00000000A1C4: 261A3012
	v_and_b32_e32 v24, s19, v25                                // 00000000A1C8: 26303213
	v_mul_lo_u32 v25, v24, 24                                  // 00000000A1CC: D2850019 00013118
	v_mul_hi_u32 v53, v13, 24                                  // 00000000A1D4: D2860035 0001310D
	v_mul_lo_u32 v24, v13, 24                                  // 00000000A1DC: D2850018 0001310D
	v_add_u32_e32 v25, v53, v25                                // 00000000A1E4: 68323335
	v_lshl_add_u64 v[68:69], v[22:23], 0, v[24:25]             // 00000000A1E8: D2080044 04610116
	global_store_dwordx2 v[68:69], v[82:83], off               // 00000000A1F0: DC748000 007F5244
	buffer_wbl2 sc0 sc1                                        // 00000000A1F8: E0A0C000 00000000
	s_waitcnt vmcnt(0)                                         // 00000000A200: BF8C0F70
	global_atomic_cmpswap_x2 v[24:25], v12, v[80:83], s[16:17] offset:32 sc0 sc1// 00000000A204: DF858020 1810500C
	s_waitcnt vmcnt(0)                                         // 00000000A20C: BF8C0F70
	v_cmp_ne_u64_e32 vcc, v[24:25], v[82:83]                   // 00000000A210: 7DDAA518
	s_and_saveexec_b64 s[90:91], vcc                           // 00000000A214: BEDA206A
	s_cbranch_execz 17                                         // 00000000A218: BF880011 <__ockl_dm_alloc+0x3960>
	s_mov_b64 s[92:93], 0                                      // 00000000A21C: BEDC0180
	s_sleep 1                                                  // 00000000A220: BF8E0001
	global_store_dwordx2 v[68:69], v[24:25], off               // 00000000A224: DC748000 007F1844
	v_mov_b32_e32 v22, s18                                     // 00000000A22C: 7E2C0212
	v_mov_b32_e32 v23, s19                                     // 00000000A230: 7E2E0213
	buffer_wbl2 sc0 sc1                                        // 00000000A234: E0A0C000 00000000
	s_waitcnt vmcnt(0)                                         // 00000000A23C: BF8C0F70
	global_atomic_cmpswap_x2 v[22:23], v12, v[22:25], s[16:17] offset:32 sc0 sc1// 00000000A240: DF858020 1610160C
	s_waitcnt vmcnt(0)                                         // 00000000A248: BF8C0F70
	v_cmp_eq_u64_e32 vcc, v[22:23], v[24:25]                   // 00000000A24C: 7DD43116
	s_or_b64 s[92:93], vcc, s[92:93]                           // 00000000A250: 87DC5C6A
	v_mov_b64_e32 v[24:25], v[22:23]                           // 00000000A254: 7E307116
	s_andn2_b64 exec, exec, s[92:93]                           // 00000000A258: 89FE5C7E
	s_cbranch_execnz 65520                                     // 00000000A25C: BF89FFF0 <__ockl_dm_alloc+0x3920>
	s_or_b64 exec, exec, s[90:91]                              // 00000000A260: 87FE5A7E
	global_load_dwordx2 v[22:23], v12, s[16:17] offset:16      // 00000000A264: DC548010 1610000C
	s_mov_b64 s[92:93], exec                                   // 00000000A26C: BEDC017E
	v_mbcnt_lo_u32_b32 v13, s92, 0                             // 00000000A270: D28C000D 0001005C
	v_mbcnt_hi_u32_b32 v13, s93, v13                           // 00000000A278: D28D000D 00021A5D
	v_cmp_eq_u32_e32 vcc, 0, v13                               // 00000000A280: 7D941A80
	s_and_saveexec_b64 s[90:91], vcc                           // 00000000A284: BEDA206A
	s_cbranch_execz 8                                          // 00000000A288: BF880008 <__ockl_dm_alloc+0x39ac>
	s_bcnt1_i32_b64 s20, s[92:93]                              // 00000000A28C: BE940D5C
	v_mov_b32_e32 v24, s20                                     // 00000000A290: 7E300214
	v_mov_b32_e32 v25, v12                                     // 00000000A294: 7E32030C
	buffer_wbl2 sc0 sc1                                        // 00000000A298: E0A0C000 00000000
	s_waitcnt vmcnt(0)                                         // 00000000A2A0: BF8C0F70
	global_atomic_add_x2 v[22:23], v[24:25], off offset:8 sc1  // 00000000A2A4: DF888008 007F1816
	s_or_b64 exec, exec, s[90:91]                              // 00000000A2AC: 87FE5A7E
	s_waitcnt vmcnt(0)                                         // 00000000A2B0: BF8C0F70
	global_load_dwordx2 v[24:25], v[22:23], off offset:16      // 00000000A2B4: DC548010 187F0016
	s_waitcnt vmcnt(0)                                         // 00000000A2BC: BF8C0F70
	v_cmp_eq_u64_e32 vcc, 0, v[24:25]                          // 00000000A2C0: 7DD43080
	s_cbranch_vccnz 12                                         // 00000000A2C4: BF87000C <__ockl_dm_alloc+0x39f8>
	global_load_dword v22, v[22:23], off offset:24             // 00000000A2C8: DC508018 167F0016
	v_mov_b32_e32 v23, v12                                     // 00000000A2D0: 7E2E030C
	s_waitcnt vmcnt(0)                                         // 00000000A2D4: BF8C0F70
	v_readfirstlane_b32 s20, v22                               // 00000000A2D8: 7E280516
	s_and_b32 m0, s20, 0xffffff                                // 00000000A2DC: 867CFF14 00FFFFFF
	buffer_wbl2 sc0 sc1                                        // 00000000A2E4: E0A0C000 00000000
	global_store_dwordx2 v[24:25], v[22:23], off sc0 sc1       // 00000000A2EC: DE758000 007F1618
	s_sendmsg sendmsg(MSG_INTERRUPT)                           // 00000000A2F4: BF900001
	s_or_b64 exec, exec, s[22:23]                              // 00000000A2F8: 87FE167E
	v_mov_b32_e32 v67, v12                                     // 00000000A2FC: 7E86030C
	v_lshl_add_u64 v[2:3], v[2:3], 0, v[66:67]                 // 00000000A300: D2080002 05090102
	v_mov_b32_e32 v13, 1                                       // 00000000A308: 7E1A0281
	s_and_saveexec_b64 s[22:23], s[10:11]                      // 00000000A30C: BE96200A
	s_cbranch_execz 6                                          // 00000000A310: BF880006 <__ockl_dm_alloc+0x3a2c>
	global_load_dword v13, v[28:29], off offset:20 sc0 sc1     // 00000000A314: DE518014 0D7F001C
	s_waitcnt vmcnt(0)                                         // 00000000A31C: BF8C0F70
	buffer_inv sc0 sc1                                         // 00000000A320: E0A4C000 00000000
	v_and_b32_e32 v13, 1, v13                                  // 00000000A328: 261A1A81
	s_or_b64 exec, exec, s[22:23]                              // 00000000A32C: 87FE167E
	v_readfirstlane_b32 s20, v13                               // 00000000A330: 7E28050D
	s_cmp_eq_u32 s20, 0                                        // 00000000A334: BF068014
	s_cbranch_scc1 3                                           // 00000000A338: BF850003 <__ockl_dm_alloc+0x3a48>
	s_mov_b64 s[22:23], 0                                      // 00000000A33C: BE960180
	s_sleep 1                                                  // 00000000A340: BF8E0001
	s_branch 1                                                 // 00000000A344: BF820001 <__ockl_dm_alloc+0x3a4c>
	s_mov_b64 s[22:23], -1                                     // 00000000A348: BE9601C1
	s_andn2_b64 vcc, exec, s[22:23]                            // 00000000A34C: 89EA167E
	s_cbranch_vccnz 65517                                      // 00000000A350: BF87FFED <__ockl_dm_alloc+0x3a08>
	global_load_dwordx2 v[2:3], v[2:3], off                    // 00000000A354: DC548000 027F0002
	s_and_saveexec_b64 s[22:23], s[10:11]                      // 00000000A35C: BE96200A
	s_cbranch_execz 54                                         // 00000000A360: BF880036 <__ockl_dm_alloc+0x3b3c>
	global_load_dwordx2 v[22:23], v12, s[16:17] offset:40      // 00000000A364: DC548028 1610000C
	global_load_dwordx2 v[68:69], v12, s[16:17] offset:24 sc0 sc1// 00000000A36C: DE558018 4410000C
	global_load_dwordx2 v[24:25], v12, s[16:17]                // 00000000A374: DC548000 1810000C
	s_waitcnt vmcnt(2)                                         // 00000000A37C: BF8C0F72
	v_readfirstlane_b32 s90, v22                               // 00000000A380: 7EB40516
	v_readfirstlane_b32 s91, v23                               // 00000000A384: 7EB60517
	s_add_u32 s20, s90, 1                                      // 00000000A388: 8014815A
	s_addc_u32 s92, s91, 0                                     // 00000000A38C: 825C805B
	s_add_u32 s10, s20, s18                                    // 00000000A390: 800A1214
	s_addc_u32 s11, s92, s19                                   // 00000000A394: 820B135C
	s_cmp_eq_u64 s[10:11], 0                                   // 00000000A398: BF12800A
	s_cselect_b32 s11, s92, s11                                // 00000000A39C: 850B0B5C
	s_cselect_b32 s10, s20, s10                                // 00000000A3A0: 850A0A14
	s_and_b64 s[18:19], s[10:11], s[90:91]                     // 00000000A3A4: 86925A0A
	s_mul_i32 s19, s19, 24                                     // 00000000A3A8: 92139813
	s_mul_hi_u32 s20, s18, 24                                  // 00000000A3AC: 96149812
	s_mul_i32 s18, s18, 24                                     // 00000000A3B0: 92129812
	s_add_i32 s19, s20, s19                                    // 00000000A3B4: 81131314
	s_waitcnt vmcnt(0)                                         // 00000000A3B8: BF8C0F70
	v_lshl_add_u64 v[28:29], v[24:25], 0, s[18:19]             // 00000000A3BC: D208001C 00490118
	v_mov_b32_e32 v66, s10                                     // 00000000A3C4: 7E84020A
	global_store_dwordx2 v[28:29], v[68:69], off               // 00000000A3C8: DC748000 007F441C
	v_mov_b32_e32 v67, s11                                     // 00000000A3D0: 7E86020B
	buffer_wbl2 sc0 sc1                                        // 00000000A3D4: E0A0C000 00000000
	s_waitcnt vmcnt(0)                                         // 00000000A3DC: BF8C0F70
	global_atomic_cmpswap_x2 v[24:25], v12, v[66:69], s[16:17] offset:24 sc0 sc1// 00000000A3E0: DF858018 1810420C
	s_waitcnt vmcnt(0)                                         // 00000000A3E8: BF8C0F70
	v_cmp_ne_u64_e32 vcc, v[24:25], v[68:69]                   // 00000000A3EC: 7DDA8918
	s_and_b64 exec, exec, vcc                                  // 00000000A3F0: 86FE6A7E
	s_cbranch_execz 17                                         // 00000000A3F4: BF880011 <__ockl_dm_alloc+0x3b3c>
	s_mov_b64 s[18:19], 0                                      // 00000000A3F8: BE920180
	s_sleep 1                                                  // 00000000A3FC: BF8E0001
	global_store_dwordx2 v[28:29], v[24:25], off               // 00000000A400: DC748000 007F181C
	v_mov_b32_e32 v22, s10                                     // 00000000A408: 7E2C020A
	v_mov_b32_e32 v23, s11                                     // 00000000A40C: 7E2E020B
	buffer_wbl2 sc0 sc1                                        // 00000000A410: E0A0C000 00000000
	s_waitcnt vmcnt(0)                                         // 00000000A418: BF8C0F70
	global_atomic_cmpswap_x2 v[22:23], v12, v[22:25], s[16:17] offset:24 sc0 sc1// 00000000A41C: DF858018 1610160C
	s_waitcnt vmcnt(0)                                         // 00000000A424: BF8C0F70
	v_cmp_eq_u64_e32 vcc, v[22:23], v[24:25]                   // 00000000A428: 7DD43116
	s_or_b64 s[18:19], vcc, s[18:19]                           // 00000000A42C: 8792126A
	v_mov_b64_e32 v[24:25], v[22:23]                           // 00000000A430: 7E307116
	s_andn2_b64 exec, exec, s[18:19]                           // 00000000A434: 89FE127E
	s_cbranch_execnz 65520                                     // 00000000A438: BF89FFF0 <__ockl_dm_alloc+0x3afc>
	s_or_b64 exec, exec, s[22:23]                              // 00000000A43C: 87FE167E
	s_or_b64 exec, exec, s[14:15]                              // 00000000A440: 87FE0E7E
	s_or_b64 exec, exec, s[12:13]                              // 00000000A444: 87FE0C7E
	s_waitcnt vmcnt(0)                                         // 00000000A448: BF8C0F70
	v_readfirstlane_b32 s12, v2                                // 00000000A44C: 7E180502
	v_readfirstlane_b32 s13, v3                                // 00000000A450: 7E1A0503
	s_cmp_eq_u64 s[12:13], 0                                   // 00000000A454: BF12800C
	s_cbranch_scc1 490                                         // 00000000A458: BF8501EA <__ockl_dm_alloc+0x4304>
	global_load_dword v10, v[32:33], off                       // 00000000A45C: DC508000 0A7F0020
	v_mbcnt_lo_u32_b32 v2, exec_lo, 0                          // 00000000A464: D28C0002 0001007E
	v_mbcnt_hi_u32_b32 v13, exec_hi, v2                        // 00000000A46C: D28D000D 0002047F
	s_bcnt1_i32_b64 s18, exec                                  // 00000000A474: BE920D7E
	s_waitcnt vmcnt(0)                                         // 00000000A478: BF8C0F70
	v_add_u32_e32 v2, 31, v10                                  // 00000000A47C: 6804149F
	v_lshrrev_b32_e32 v11, 5, v2                               // 00000000A480: 20160485
	s_and_saveexec_b64 s[10:11], s[0:1]                        // 00000000A484: BE8A2000
	s_xor_b64 s[10:11], exec, s[10:11]                         // 00000000A488: 888A0A7E
	s_cbranch_execz 48                                         // 00000000A48C: BF880030 <__ockl_dm_alloc+0x3c50>
	global_load_dword v22, v[32:33], off offset:20             // 00000000A490: DC508014 167F0020
	v_cmp_lt_u32_e32 vcc, v13, v11                             // 00000000A498: 7D92170D
	s_and_saveexec_b64 s[14:15], vcc                           // 00000000A49C: BE8E206A
	s_cbranch_execz 18                                         // 00000000A4A0: BF880012 <__ockl_dm_alloc+0x3bec>
	v_lshlrev_b32_e32 v2, 2, v13                               // 00000000A4A4: 24041A82
	v_mov_b32_e32 v3, v12                                      // 00000000A4A8: 7E06030C
	v_lshl_add_u64 v[2:3], s[12:13], 0, v[2:3]                 // 00000000A4AC: D2080002 0409000C
	v_lshl_add_u64 v[2:3], v[2:3], 0, 16                       // 00000000A4B4: D2080002 02410102
	s_lshl_b32 s20, s18, 2                                     // 00000000A4BC: 8E148212
	s_mov_b64 s[16:17], 0                                      // 00000000A4C0: BE900180
	v_mov_b32_e32 v23, v13                                     // 00000000A4C4: 7E2E030D
	v_add_u32_e32 v23, s18, v23                                // 00000000A4C8: 682E2E12
	v_cmp_ge_u32_e32 vcc, v23, v11                             // 00000000A4CC: 7D9C1717
	global_store_dword v[2:3], v12, off                        // 00000000A4D0: DC708000 007F0C02
	s_or_b64 s[16:17], vcc, s[16:17]                           // 00000000A4D8: 8790106A
	v_lshl_add_u64 v[2:3], v[2:3], 0, s[20:21]                 // 00000000A4DC: D2080002 00510102
	s_andn2_b64 exec, exec, s[16:17]                           // 00000000A4E4: 89FE107E
	s_cbranch_execnz 65527                                     // 00000000A4E8: BF89FFF7 <__ockl_dm_alloc+0x3bc8>
	s_or_b64 exec, exec, s[14:15]                              // 00000000A4EC: 87FE0E7E
	global_load_dword v2, v[32:33], off offset:16              // 00000000A4F0: DC508010 027F0020
	s_waitcnt vmcnt(0)                                         // 00000000A4F8: BF8C0F70
	v_mad_u64_u32 v[2:3], s[14:15], v22, v13, v[2:3]           // 00000000A4FC: D1E80E02 040A1B16
	v_cmp_lt_u32_e32 vcc, v2, v10                              // 00000000A504: 7D921502
	s_and_saveexec_b64 s[14:15], vcc                           // 00000000A508: BE8E206A
	s_cbranch_execz 15                                         // 00000000A50C: BF88000F <__ockl_dm_alloc+0x3c4c>
	v_mul_lo_u32 v3, v22, s18                                  // 00000000A510: D2850003 00002516
	s_mov_b64 s[16:17], 0                                      // 00000000A518: BE900180
	v_lshlrev_b32_e64 v22, v2, 1                               // 00000000A51C: D1120016 00010302
	v_lshrrev_b32_e32 v23, 3, v2                               // 00000000A524: 202E0483
	v_add_u32_e32 v2, v2, v3                                   // 00000000A528: 68040702
	v_cmp_ge_u32_e32 vcc, v2, v10                              // 00000000A52C: 7D9C1502
	v_and_b32_e32 v23, 0x1ffffffc, v23                         // 00000000A530: 262E2EFF 1FFFFFFC
	s_or_b64 s[16:17], vcc, s[16:17]                           // 00000000A538: 8790106A
	global_store_dword v23, v22, s[12:13] offset:16            // 00000000A53C: DC708010 000C1617
	s_andn2_b64 exec, exec, s[16:17]                           // 00000000A544: 89FE107E
	s_cbranch_execnz 65524                                     // 00000000A548: BF89FFF4 <__ockl_dm_alloc+0x3c1c>
	s_or_b64 exec, exec, s[14:15]                              // 00000000A54C: 87FE0E7E
	s_andn2_saveexec_b64 s[10:11], s[10:11]                    // 00000000A550: BE8A230A
	s_cbranch_execz 25                                         // 00000000A554: BF880019 <__ockl_dm_alloc+0x3cbc>
	v_cmp_lt_u32_e32 vcc, v13, v11                             // 00000000A558: 7D92170D
	s_and_saveexec_b64 s[14:15], vcc                           // 00000000A55C: BE8E206A
	s_cbranch_execz 21                                         // 00000000A560: BF880015 <__ockl_dm_alloc+0x3cb8>
	global_load_dword v22, v[32:33], off offset:24             // 00000000A564: DC508018 167F0020
	v_lshlrev_b32_e32 v2, 2, v13                               // 00000000A56C: 24041A82
	v_mov_b32_e32 v3, v12                                      // 00000000A570: 7E06030C
	v_lshl_add_u64 v[2:3], s[12:13], 0, v[2:3]                 // 00000000A574: D2080002 0409000C
	v_lshl_add_u64 v[2:3], v[2:3], 0, 16                       // 00000000A57C: D2080002 02410102
	s_lshl_b32 s20, s18, 2                                     // 00000000A584: 8E148212
	s_mov_b64 s[16:17], 0                                      // 00000000A588: BE900180
	v_mov_b32_e32 v23, v13                                     // 00000000A58C: 7E2E030D
	s_waitcnt vmcnt(0)                                         // 00000000A590: BF8C0F70
	v_add_u32_e32 v23, s18, v23                                // 00000000A594: 682E2E12
	v_cmp_ge_u32_e32 vcc, v23, v11                             // 00000000A598: 7D9C1717
	global_store_dword v[2:3], v22, off                        // 00000000A59C: DC708000 007F1602
	s_or_b64 s[16:17], vcc, s[16:17]                           // 00000000A5A4: 8790106A
	v_lshl_add_u64 v[2:3], v[2:3], 0, s[20:21]                 // 00000000A5A8: D2080002 00510102
	s_andn2_b64 exec, exec, s[16:17]                           // 00000000A5B0: 89FE107E
	s_cbranch_execnz 65527                                     // 00000000A5B4: BF89FFF7 <__ockl_dm_alloc+0x3c94>
	s_or_b64 exec, exec, s[14:15]                              // 00000000A5B8: 87FE0E7E
	s_or_b64 exec, exec, s[10:11]                              // 00000000A5BC: 87FE0A7E
	v_cmp_eq_u32_e32 vcc, 0, v13                               // 00000000A5C0: 7D941A80
	s_and_saveexec_b64 s[10:11], vcc                           // 00000000A5C4: BE8A206A
	s_cbranch_execz 16                                         // 00000000A5C8: BF880010 <__ockl_dm_alloc+0x3d0c>
	s_and_saveexec_b64 s[14:15], s[2:3]                        // 00000000A5CC: BE8E2002
	s_cbranch_execz 11                                         // 00000000A5D0: BF88000B <__ockl_dm_alloc+0x3d00>
	v_add_u32_e32 v2, -1, v11                                  // 00000000A5D4: 680416C1
	v_mov_b32_e32 v3, v12                                      // 00000000A5D8: 7E06030C
	v_lshl_add_u64 v[2:3], v[2:3], 2, s[12:13]                 // 00000000A5DC: D2080002 00310502
	global_load_dword v11, v[2:3], off offset:16               // 00000000A5E4: DC508010 0B7F0002
	s_waitcnt vmcnt(0)                                         // 00000000A5EC: BF8C0F70
	v_lshl_or_b32 v10, -1, v10, v11                            // 00000000A5F0: D200000A 042E14C1
	global_store_dword v[2:3], v10, off offset:16              // 00000000A5F8: DC708010 007F0A02
	s_or_b64 exec, exec, s[14:15]                              // 00000000A600: 87FE0E7E
	global_store_dwordx4 v12, v[6:9], s[12:13]                 // 00000000A604: DC7C8000 000C060C
	s_or_b64 exec, exec, s[10:11]                              // 00000000A60C: 87FE0A7E
	v_mov_b32_e32 v2, s95                                      // 00000000A610: 7E04025F
	s_and_saveexec_b64 s[10:11], s[6:7]                        // 00000000A614: BE8A2006
	s_cbranch_execz 2                                          // 00000000A618: BF880002 <__ockl_dm_alloc+0x3d24>
	global_load_dword v2, v[30:31], off offset:2048 sc1        // 00000000A61C: DE508800 027F001E
	s_or_b64 exec, exec, s[10:11]                              // 00000000A624: 87FE0A7E
	s_waitcnt vmcnt(0)                                         // 00000000A628: BF8C0F70
	v_readfirstlane_b32 s95, v2                                // 00000000A62C: 7EBE0502
	s_cmp_eq_u32 s95, 0x10100                                  // 00000000A630: BF06FF5F 00010100
	s_cbranch_scc1 63                                          // 00000000A638: BF85003F <__ockl_dm_alloc+0x3e38>
	v_mov_b32_e32 v2, s30                                      // 00000000A63C: 7E04021E
	s_and_saveexec_b64 s[10:11], s[6:7]                        // 00000000A640: BE8A2006
	s_cbranch_execz 2                                          // 00000000A644: BF880002 <__ockl_dm_alloc+0x3d50>
	global_load_dword v2, v[38:39], off sc1                    // 00000000A648: DE508000 027F0026
	s_or_b64 exec, exec, s[10:11]                              // 00000000A650: 87FE0A7E
	s_waitcnt vmcnt(0)                                         // 00000000A654: BF8C0F70
	v_readfirstlane_b32 s30, v2                                // 00000000A658: 7E3C0502
	s_mov_b64 s[14:15], -1                                     // 00000000A65C: BE8E01C1
	s_cmp_lg_u32 s95, s30                                      // 00000000A660: BF071E5F
	s_mov_b64 s[16:17], -1                                     // 00000000A664: BE9001C1
	s_cbranch_scc0 49                                          // 00000000A668: BF840031 <__ockl_dm_alloc+0x3e30>
	v_mov_b32_e32 v10, 0                                       // 00000000A66C: 7E140280
	v_mov_b32_e32 v11, 0                                       // 00000000A670: 7E160280
	s_and_saveexec_b64 s[10:11], s[6:7]                        // 00000000A674: BE8A2006
	s_cbranch_execz 37                                         // 00000000A678: BF880025 <__ockl_dm_alloc+0x3e10>
	s_cmpk_lt_u32 s95, 0x100                                   // 00000000A67C: B65F0100
	s_mov_b32 s14, s95                                         // 00000000A680: BE8E005F
	v_mov_b64_e32 v[2:3], v[36:37]                             // 00000000A684: 7E047124
	s_cbranch_scc1 9                                           // 00000000A688: BF850009 <__ockl_dm_alloc+0x3db0>
	s_add_i32 s14, s95, 0xffffff00                             // 00000000A68C: 810EFF5F FFFFFF00
	s_lshr_b32 s14, s14, 8                                     // 00000000A694: 8F0E880E
	v_mad_u64_u32 v[2:3], s[14:15], s14, 24, v[36:37]          // 00000000A698: D1E80E02 0491300E
	global_load_dwordx2 v[2:3], v[2:3], off sc1                // 00000000A6A0: DE548000 027F0002
	s_and_b32 s14, s95, 0xff                                   // 00000000A6A8: 860EFF5F 000000FF
	v_mov_b32_e32 v10, s95                                     // 00000000A6B0: 7E14025F
	s_waitcnt vmcnt(0)                                         // 00000000A6B4: BF8C0F70
	v_mad_u64_u32 v[2:3], s[14:15], s14, 24, v[2:3]            // 00000000A6B8: D1E80E02 0409300E
	global_store_dword v12, v10, s[12:13] offset:4             // 00000000A6C0: DC708004 000C0A0C
	v_mov_b32_e32 v10, s12                                     // 00000000A6C8: 7E14020C
	v_mov_b32_e32 v11, s13                                     // 00000000A6CC: 7E16020D
	v_mov_b32_e32 v13, v12                                     // 00000000A6D0: 7E1A030C
	global_atomic_cmpswap_x2 v[22:23], v[2:3], v[10:13], off offset:8 sc0// 00000000A6D4: DD858008 167F0A02
	s_waitcnt vmcnt(0)                                         // 00000000A6DC: BF8C0F70
	v_cmp_eq_u64_e32 vcc, 0, v[22:23]                          // 00000000A6E0: 7DD42C80
	v_mov_b32_e32 v10, 0                                       // 00000000A6E4: 7E140280
	v_mov_b32_e32 v11, 0                                       // 00000000A6E8: 7E160280
	s_and_saveexec_b64 s[14:15], vcc                           // 00000000A6EC: BE8E206A
	s_cbranch_execz 6                                          // 00000000A6F0: BF880006 <__ockl_dm_alloc+0x3e0c>
	buffer_wbl2 sc1                                            // 00000000A6F4: E0A08000 00000000
	global_atomic_add v[30:31], v5, off offset:2048            // 00000000A6FC: DD088800 007F051E
	v_mov_b32_e32 v10, v3                                      // 00000000A704: 7E140303
	v_mov_b32_e32 v11, v2                                      // 00000000A708: 7E160302
	s_or_b64 exec, exec, s[14:15]                              // 00000000A70C: 87FE0E7E
	s_or_b64 exec, exec, s[10:11]                              // 00000000A710: 87FE0A7E
	v_readfirstlane_b32 s10, v11                               // 00000000A714: 7E14050B
	v_readfirstlane_b32 s11, v10                               // 00000000A718: 7E16050A
	s_cmp_lg_u64 s[10:11], 0                                   // 00000000A71C: BF13800A
	s_cbranch_scc1 2                                           // 00000000A720: BF850002 <__ockl_dm_alloc+0x3e2c>
	s_mov_b64 s[16:17], 0                                      // 00000000A724: BE900180
	s_sleep 2                                                  // 00000000A728: BF8E0002
	s_mov_b64 s[14:15], 0                                      // 00000000A72C: BE8E0180
	s_mov_b64 s[18:19], 0                                      // 00000000A730: BE920180
	s_branch 3                                                 // 00000000A734: BF820003 <__ockl_dm_alloc+0x3e44>
	s_mov_b64 s[18:19], -1                                     // 00000000A738: BE9201C1
	s_mov_b64 s[14:15], 0                                      // 00000000A73C: BE8E0180
	s_mov_b64 s[16:17], -1                                     // 00000000A740: BE9001C1
	s_and_b64 vcc, exec, s[16:17]                              // 00000000A744: 86EA107E
	s_cbranch_vccz 65457                                       // 00000000A748: BF86FFB1 <__ockl_dm_alloc+0x3d10>
	s_and_b64 vcc, exec, s[18:19]                              // 00000000A74C: 86EA127E
	s_cbranch_vccnz 302                                        // 00000000A750: BF87012E <__ockl_dm_alloc+0x430c>
	s_xor_b64 s[14:15], s[14:15], -1                           // 00000000A754: 888EC10E
	s_mov_b64 s[16:17], -1                                     // 00000000A758: BE9001C1
	s_and_b64 vcc, exec, s[14:15]                              // 00000000A75C: 86EA0E7E
	s_cbranch_vccz 1                                           // 00000000A760: BF860001 <__ockl_dm_alloc+0x3e68>
	s_mov_b64 s[16:17], 0                                      // 00000000A764: BE900180
	s_mov_b64 s[14:15], 0                                      // 00000000A768: BE8E0180
	s_andn2_b64 vcc, exec, s[16:17]                            // 00000000A76C: 89EA107E
	v_mov_b64_e32 v[10:11], s[10:11]                           // 00000000A770: 7E14700A
	s_cbranch_vccnz 64998                                      // 00000000A774: BF87FDE6 <__ockl_dm_alloc+0x3610>
	s_and_saveexec_b64 s[14:15], s[6:7]                        // 00000000A778: BE8E2006
	s_cbranch_execz 285                                        // 00000000A77C: BF88011D <__ockl_dm_alloc+0x42f4>
	s_load_dwordx2 s[16:17], s[8:9], 0x50                      // 00000000A780: C0060404 00000050
	v_readfirstlane_b32 s10, v102                              // 00000000A788: 7E140566
	v_mov_b64_e32 v[2:3], 0                                    // 00000000A78C: 7E047080
	s_nop 0                                                    // 00000000A790: BF800000
	v_cmp_eq_u32_e64 s[10:11], s10, v102                       // 00000000A794: D0CA000A 0002CC0A
	s_and_saveexec_b64 s[18:19], s[10:11]                      // 00000000A79C: BE92200A
	s_cbranch_execz 65                                         // 00000000A7A0: BF880041 <__ockl_dm_alloc+0x3fa8>
	s_waitcnt lgkmcnt(0)                                       // 00000000A7A4: BF8CC07F
	global_load_dwordx2 v[24:25], v12, s[16:17] offset:24 sc0 sc1// 00000000A7A8: DE558018 1810000C
	s_waitcnt vmcnt(0)                                         // 00000000A7B0: BF8C0F70
	buffer_inv sc0 sc1                                         // 00000000A7B4: E0A4C000 00000000
	global_load_dwordx2 v[2:3], v12, s[16:17] offset:40        // 00000000A7BC: DC548028 0210000C
	global_load_dwordx2 v[10:11], v12, s[16:17]                // 00000000A7C4: DC548000 0A10000C
	s_waitcnt vmcnt(1)                                         // 00000000A7CC: BF8C0F71
	v_and_b32_e32 v2, v2, v24                                  // 00000000A7D0: 26043102
	v_and_b32_e32 v3, v3, v25                                  // 00000000A7D4: 26063303
	v_mul_lo_u32 v3, v3, 24                                    // 00000000A7D8: D2850003 00013103
	v_mul_hi_u32 v13, v2, 24                                   // 00000000A7E0: D286000D 00013102
	v_add_u32_e32 v3, v13, v3                                  // 00000000A7E8: 6806070D
	v_mul_lo_u32 v2, v2, 24                                    // 00000000A7EC: D2850002 00013102
	s_waitcnt vmcnt(0)                                         // 00000000A7F4: BF8C0F70
	v_lshl_add_u64 v[2:3], v[10:11], 0, v[2:3]                 // 00000000A7F8: D2080002 0409010A
	global_load_dwordx2 v[22:23], v[2:3], off sc0 sc1          // 00000000A800: DE558000 167F0002
	s_waitcnt vmcnt(0)                                         // 00000000A808: BF8C0F70
	global_atomic_cmpswap_x2 v[2:3], v12, v[22:25], s[16:17] offset:24 sc0 sc1// 00000000A80C: DF858018 0210160C
	s_waitcnt vmcnt(0)                                         // 00000000A814: BF8C0F70
	buffer_inv sc0 sc1                                         // 00000000A818: E0A4C000 00000000
	v_cmp_ne_u64_e32 vcc, v[2:3], v[24:25]                     // 00000000A820: 7DDA3102
	s_and_saveexec_b64 s[22:23], vcc                           // 00000000A824: BE96206A
	s_cbranch_execz 30                                         // 00000000A828: BF88001E <__ockl_dm_alloc+0x3fa4>
	s_mov_b64 s[90:91], 0                                      // 00000000A82C: BEDA0180
	s_sleep 1                                                  // 00000000A830: BF8E0001
	global_load_dwordx2 v[10:11], v12, s[16:17] offset:40      // 00000000A834: DC548028 0A10000C
	global_load_dwordx2 v[22:23], v12, s[16:17]                // 00000000A83C: DC548000 1610000C
	v_mov_b64_e32 v[24:25], v[2:3]                             // 00000000A844: 7E307102
	s_waitcnt vmcnt(1)                                         // 00000000A848: BF8C0F71
	v_and_b32_e32 v2, v10, v24                                 // 00000000A84C: 2604310A
	s_waitcnt vmcnt(0)                                         // 00000000A850: BF8C0F70
	v_mad_u64_u32 v[2:3], s[92:93], v2, 24, v[22:23]           // 00000000A854: D1E85C02 04593102
	v_and_b32_e32 v11, v11, v25                                // 00000000A85C: 2616330B
	v_mov_b32_e32 v10, v3                                      // 00000000A860: 7E140303
	v_mad_u64_u32 v[10:11], s[92:93], v11, 24, v[10:11]        // 00000000A864: D1E85C0A 0429310B
	v_mov_b32_e32 v3, v10                                      // 00000000A86C: 7E06030A
	global_load_dwordx2 v[22:23], v[2:3], off sc0 sc1          // 00000000A870: DE558000 167F0002
	s_waitcnt vmcnt(0)                                         // 00000000A878: BF8C0F70
	global_atomic_cmpswap_x2 v[2:3], v12, v[22:25], s[16:17] offset:24 sc0 sc1// 00000000A87C: DF858018 0210160C
	s_waitcnt vmcnt(0)                                         // 00000000A884: BF8C0F70
	buffer_inv sc0 sc1                                         // 00000000A888: E0A4C000 00000000
	v_cmp_eq_u64_e32 vcc, v[2:3], v[24:25]                     // 00000000A890: 7DD43102
	s_or_b64 s[90:91], vcc, s[90:91]                           // 00000000A894: 87DA5A6A
	s_andn2_b64 exec, exec, s[90:91]                           // 00000000A898: 89FE5A7E
	s_cbranch_execnz 65508                                     // 00000000A89C: BF89FFE4 <__ockl_dm_alloc+0x3f30>
	s_or_b64 exec, exec, s[90:91]                              // 00000000A8A0: 87FE5A7E
	s_or_b64 exec, exec, s[22:23]                              // 00000000A8A4: 87FE167E
	s_or_b64 exec, exec, s[18:19]                              // 00000000A8A8: 87FE127E
	s_waitcnt lgkmcnt(0)                                       // 00000000A8AC: BF8CC07F
	global_load_dwordx2 v[10:11], v12, s[16:17] offset:40      // 00000000A8B0: DC548028 0A10000C
	global_load_dwordx4 v[22:25], v12, s[16:17]                // 00000000A8B8: DC5C8000 1610000C
	v_readfirstlane_b32 s19, v3                                // 00000000A8C0: 7E260503
	v_readfirstlane_b32 s18, v2                                // 00000000A8C4: 7E240502
	s_mov_b64 s[22:23], exec                                   // 00000000A8C8: BE96017E
	s_waitcnt vmcnt(1)                                         // 00000000A8CC: BF8C0F71
	v_readfirstlane_b32 s90, v10                               // 00000000A8D0: 7EB4050A
	v_readfirstlane_b32 s91, v11                               // 00000000A8D4: 7EB6050B
	s_and_b64 s[90:91], s[90:91], s[18:19]                     // 00000000A8D8: 86DA125A
	s_mul_i32 s20, s91, 24                                     // 00000000A8DC: 9214985B
	s_mul_hi_u32 s92, s90, 24                                  // 00000000A8E0: 965C985A
	s_add_i32 s93, s92, s20                                    // 00000000A8E4: 815D145C
	s_mul_i32 s92, s90, 24                                     // 00000000A8E8: 925C985A
	s_waitcnt vmcnt(0)                                         // 00000000A8EC: BF8C0F70
	v_lshl_add_u64 v[10:11], v[22:23], 0, s[92:93]             // 00000000A8F0: D208000A 01710116
	s_and_saveexec_b64 s[92:93], s[10:11]                      // 00000000A8F8: BEDC200A
	s_cbranch_execz 3                                          // 00000000A8FC: BF880003 <__ockl_dm_alloc+0x400c>
	v_mov_b64_e32 v[2:3], s[22:23]                             // 00000000A900: 7E047016
	global_store_dwordx4 v[10:11], v[2:5], off offset:8        // 00000000A904: DC7C8008 007F020A
	s_or_b64 exec, exec, s[92:93]                              // 00000000A90C: 87FE5C7E
	s_lshl_b64 s[22:23], s[90:91], 12                          // 00000000A910: 8E968C5A
	v_lshl_add_u64 v[2:3], v[24:25], 0, s[22:23]               // 00000000A914: D2080002 00590118
	s_mov_b32 s22, s21                                         // 00000000A91C: BE960015
	s_mov_b32 s23, s21                                         // 00000000A920: BE970015
	s_mov_b32 s20, s21                                         // 00000000A924: BE940015
	v_mov_b64_e32 v[68:69], s[22:23]                           // 00000000A928: 7E887016
	v_lshlrev_b32_e32 v13, 6, v102                             // 00000000A92C: 241ACC86
	v_mov_b64_e32 v[24:25], s[12:13]                           // 00000000A930: 7E30700C
	v_readfirstlane_b32 s12, v2                                // 00000000A934: 7E180502
	v_readfirstlane_b32 s13, v3                                // 00000000A938: 7E1A0503
	v_mov_b64_e32 v[66:67], s[20:21]                           // 00000000A93C: 7E847014
	s_nop 3                                                    // 00000000A940: BF800003
	global_store_dwordx2 v13, v[24:25], s[12:13]               // 00000000A944: DC748000 000C180D
	global_store_dwordx4 v13, v[66:69], s[12:13] offset:8      // 00000000A94C: DC7C8008 000C420D
	global_store_dwordx4 v13, v[66:69], s[12:13] offset:24     // 00000000A954: DC7C8018 000C420D
	global_store_dwordx4 v13, v[66:69], s[12:13] offset:40     // 00000000A95C: DC7C8028 000C420D
	global_store_dwordx2 v13, v[54:55], s[12:13] offset:56     // 00000000A964: DC748038 000C360D
	s_and_saveexec_b64 s[12:13], s[10:11]                      // 00000000A96C: BE8C200A
	s_cbranch_execz 84                                         // 00000000A970: BF880054 <__ockl_dm_alloc+0x41c4>
	global_load_dwordx2 v[68:69], v12, s[16:17] offset:32 sc0 sc1// 00000000A974: DE558020 4410000C
	global_load_dwordx2 v[2:3], v12, s[16:17] offset:40        // 00000000A97C: DC548028 0210000C
	v_mov_b32_e32 v66, s18                                     // 00000000A984: 7E840212
	v_mov_b32_e32 v67, s19                                     // 00000000A988: 7E860213
	s_waitcnt vmcnt(0)                                         // 00000000A98C: BF8C0F70
	v_and_b32_e32 v2, s18, v2                                  // 00000000A990: 26040412
	v_and_b32_e32 v3, s19, v3                                  // 00000000A994: 26060613
	v_mul_lo_u32 v3, v3, 24                                    // 00000000A998: D2850003 00013103
	v_mul_hi_u32 v13, v2, 24                                   // 00000000A9A0: D286000D 00013102
	v_mul_lo_u32 v2, v2, 24                                    // 00000000A9A8: D2850002 00013102
	v_add_u32_e32 v3, v13, v3                                  // 00000000A9B0: 6806070D
	v_lshl_add_u64 v[2:3], v[22:23], 0, v[2:3]                 // 00000000A9B4: D2080002 04090116
	global_store_dwordx2 v[2:3], v[68:69], off                 // 00000000A9BC: DC748000 007F4402
	buffer_wbl2 sc0 sc1                                        // 00000000A9C4: E0A0C000 00000000
	s_waitcnt vmcnt(0)                                         // 00000000A9CC: BF8C0F70
	global_atomic_cmpswap_x2 v[24:25], v12, v[66:69], s[16:17] offset:32 sc0 sc1// 00000000A9D0: DF858020 1810420C
	s_waitcnt vmcnt(0)                                         // 00000000A9D8: BF8C0F70
	v_cmp_ne_u64_e32 vcc, v[24:25], v[68:69]                   // 00000000A9DC: 7DDA8918
	s_and_saveexec_b64 s[22:23], vcc                           // 00000000A9E0: BE96206A
	s_cbranch_execz 17                                         // 00000000A9E4: BF880011 <__ockl_dm_alloc+0x412c>
	s_mov_b64 s[90:91], 0                                      // 00000000A9E8: BEDA0180
	s_sleep 1                                                  // 00000000A9EC: BF8E0001
	global_store_dwordx2 v[2:3], v[24:25], off                 // 00000000A9F0: DC748000 007F1802
	v_mov_b32_e32 v22, s18                                     // 00000000A9F8: 7E2C0212
	v_mov_b32_e32 v23, s19                                     // 00000000A9FC: 7E2E0213
	buffer_wbl2 sc0 sc1                                        // 00000000AA00: E0A0C000 00000000
	s_waitcnt vmcnt(0)                                         // 00000000AA08: BF8C0F70
	global_atomic_cmpswap_x2 v[22:23], v12, v[22:25], s[16:17] offset:32 sc0 sc1// 00000000AA0C: DF858020 1610160C
	s_waitcnt vmcnt(0)                                         // 00000000AA14: BF8C0F70
	v_cmp_eq_u64_e32 vcc, v[22:23], v[24:25]                   // 00000000AA18: 7DD43116
	s_or_b64 s[90:91], vcc, s[90:91]                           // 00000000AA1C: 87DA5A6A
	v_mov_b64_e32 v[24:25], v[22:23]                           // 00000000AA20: 7E307116
	s_andn2_b64 exec, exec, s[90:91]                           // 00000000AA24: 89FE5A7E
	s_cbranch_execnz 65520                                     // 00000000AA28: BF89FFF0 <__ockl_dm_alloc+0x40ec>
	s_or_b64 exec, exec, s[22:23]                              // 00000000AA2C: 87FE167E
	global_load_dwordx2 v[2:3], v12, s[16:17] offset:16        // 00000000AA30: DC548010 0210000C
	s_mov_b64 s[90:91], exec                                   // 00000000AA38: BEDA017E
	v_mbcnt_lo_u32_b32 v13, s90, 0                             // 00000000AA3C: D28C000D 0001005A
	v_mbcnt_hi_u32_b32 v13, s91, v13                           // 00000000AA44: D28D000D 00021A5B
	v_cmp_eq_u32_e32 vcc, 0, v13                               // 00000000AA4C: 7D941A80
	s_and_saveexec_b64 s[22:23], vcc                           // 00000000AA50: BE96206A
	s_cbranch_execz 8                                          // 00000000AA54: BF880008 <__ockl_dm_alloc+0x4178>
	s_bcnt1_i32_b64 s20, s[90:91]                              // 00000000AA58: BE940D5A
	v_mov_b32_e32 v22, s20                                     // 00000000AA5C: 7E2C0214
	v_mov_b32_e32 v23, v12                                     // 00000000AA60: 7E2E030C
	buffer_wbl2 sc0 sc1                                        // 00000000AA64: E0A0C000 00000000
	s_waitcnt vmcnt(0)                                         // 00000000AA6C: BF8C0F70
	global_atomic_add_x2 v[2:3], v[22:23], off offset:8 sc1    // 00000000AA70: DF888008 007F1602
	s_or_b64 exec, exec, s[22:23]                              // 00000000AA78: 87FE167E
	s_waitcnt vmcnt(0)                                         // 00000000AA7C: BF8C0F70
	global_load_dwordx2 v[22:23], v[2:3], off offset:16        // 00000000AA80: DC548010 167F0002
	s_waitcnt vmcnt(0)                                         // 00000000AA88: BF8C0F70
	v_cmp_eq_u64_e32 vcc, 0, v[22:23]                          // 00000000AA8C: 7DD42C80
	s_cbranch_vccnz 12                                         // 00000000AA90: BF87000C <__ockl_dm_alloc+0x41c4>
	global_load_dword v2, v[2:3], off offset:24                // 00000000AA94: DC508018 027F0002
	v_mov_b32_e32 v3, v12                                      // 00000000AA9C: 7E06030C
	s_waitcnt vmcnt(0)                                         // 00000000AAA0: BF8C0F70
	v_readfirstlane_b32 s20, v2                                // 00000000AAA4: 7E280502
	s_and_b32 m0, s20, 0xffffff                                // 00000000AAA8: 867CFF14 00FFFFFF
	buffer_wbl2 sc0 sc1                                        // 00000000AAB0: E0A0C000 00000000
	global_store_dwordx2 v[22:23], v[2:3], off sc0 sc1         // 00000000AAB8: DE758000 007F0216
	s_sendmsg sendmsg(MSG_INTERRUPT)                           // 00000000AAC0: BF900001
	s_or_b64 exec, exec, s[12:13]                              // 00000000AAC4: 87FE0C7E
	v_mov_b32_e32 v2, 1                                        // 00000000AAC8: 7E040281
	s_and_saveexec_b64 s[12:13], s[10:11]                      // 00000000AACC: BE8C200A
	s_cbranch_execz 6                                          // 00000000AAD0: BF880006 <__ockl_dm_alloc+0x41ec>
	global_load_dword v2, v[10:11], off offset:20 sc0 sc1      // 00000000AAD4: DE518014 027F000A
	s_waitcnt vmcnt(0)                                         // 00000000AADC: BF8C0F70
	buffer_inv sc0 sc1                                         // 00000000AAE0: E0A4C000 00000000
	v_and_b32_e32 v2, 1, v2                                    // 00000000AAE8: 26040481
	s_or_b64 exec, exec, s[12:13]                              // 00000000AAEC: 87FE0C7E
	v_readfirstlane_b32 s12, v2                                // 00000000AAF0: 7E180502
	s_cmp_eq_u32 s12, 0                                        // 00000000AAF4: BF06800C
	s_cbranch_scc1 3                                           // 00000000AAF8: BF850003 <__ockl_dm_alloc+0x4208>
	s_mov_b64 s[12:13], 0                                      // 00000000AAFC: BE8C0180
	s_sleep 1                                                  // 00000000AB00: BF8E0001
	s_branch 1                                                 // 00000000AB04: BF820001 <__ockl_dm_alloc+0x420c>
	s_mov_b64 s[12:13], -1                                     // 00000000AB08: BE8C01C1
	s_andn2_b64 vcc, exec, s[12:13]                            // 00000000AB0C: 89EA0C7E
	s_cbranch_vccnz 65517                                      // 00000000AB10: BF87FFED <__ockl_dm_alloc+0x41c8>
	s_and_b64 exec, exec, s[10:11]                             // 00000000AB14: 86FE0A7E
	s_cbranch_execz 54                                         // 00000000AB18: BF880036 <__ockl_dm_alloc+0x42f4>
	global_load_dwordx2 v[2:3], v12, s[16:17] offset:40        // 00000000AB1C: DC548028 0210000C
	global_load_dwordx2 v[68:69], v12, s[16:17] offset:24 sc0 sc1// 00000000AB24: DE558018 4410000C
	global_load_dwordx2 v[10:11], v12, s[16:17]                // 00000000AB2C: DC548000 0A10000C
	s_waitcnt vmcnt(2)                                         // 00000000AB34: BF8C0F72
	v_readfirstlane_b32 s12, v2                                // 00000000AB38: 7E180502
	v_readfirstlane_b32 s13, v3                                // 00000000AB3C: 7E1A0503
	s_add_u32 s20, s12, 1                                      // 00000000AB40: 8014810C
	s_addc_u32 s22, s13, 0                                     // 00000000AB44: 8216800D
	s_add_u32 s10, s20, s18                                    // 00000000AB48: 800A1214
	s_addc_u32 s11, s22, s19                                   // 00000000AB4C: 820B1316
	s_cmp_eq_u64 s[10:11], 0                                   // 00000000AB50: BF12800A
	s_cselect_b32 s11, s22, s11                                // 00000000AB54: 850B0B16
	s_cselect_b32 s10, s20, s10                                // 00000000AB58: 850A0A14
	s_and_b64 s[12:13], s[10:11], s[12:13]                     // 00000000AB5C: 868C0C0A
	s_mul_i32 s13, s13, 24                                     // 00000000AB60: 920D980D
	s_mul_hi_u32 s18, s12, 24                                  // 00000000AB64: 9612980C
	s_mul_i32 s12, s12, 24                                     // 00000000AB68: 920C980C
	s_add_i32 s13, s18, s13                                    // 00000000AB6C: 810D0D12
	s_waitcnt vmcnt(0)                                         // 00000000AB70: BF8C0F70
	v_lshl_add_u64 v[2:3], v[10:11], 0, s[12:13]               // 00000000AB74: D2080002 0031010A
	v_mov_b32_e32 v66, s10                                     // 00000000AB7C: 7E84020A
	global_store_dwordx2 v[2:3], v[68:69], off                 // 00000000AB80: DC748000 007F4402
	v_mov_b32_e32 v67, s11                                     // 00000000AB88: 7E86020B
	buffer_wbl2 sc0 sc1                                        // 00000000AB8C: E0A0C000 00000000
	s_waitcnt vmcnt(0)                                         // 00000000AB94: BF8C0F70
	global_atomic_cmpswap_x2 v[24:25], v12, v[66:69], s[16:17] offset:24 sc0 sc1// 00000000AB98: DF858018 1810420C
	s_waitcnt vmcnt(0)                                         // 00000000ABA0: BF8C0F70
	v_cmp_ne_u64_e32 vcc, v[24:25], v[68:69]                   // 00000000ABA4: 7DDA8918
	s_and_b64 exec, exec, vcc                                  // 00000000ABA8: 86FE6A7E
	s_cbranch_execz 17                                         // 00000000ABAC: BF880011 <__ockl_dm_alloc+0x42f4>
	s_mov_b64 s[12:13], 0                                      // 00000000ABB0: BE8C0180
	s_sleep 1                                                  // 00000000ABB4: BF8E0001
	global_store_dwordx2 v[2:3], v[24:25], off                 // 00000000ABB8: DC748000 007F1802
	v_mov_b32_e32 v22, s10                                     // 00000000ABC0: 7E2C020A
	v_mov_b32_e32 v23, s11                                     // 00000000ABC4: 7E2E020B
	buffer_wbl2 sc0 sc1                                        // 00000000ABC8: E0A0C000 00000000
	s_waitcnt vmcnt(0)                                         // 00000000ABD0: BF8C0F70
	global_atomic_cmpswap_x2 v[10:11], v12, v[22:25], s[16:17] offset:24 sc0 sc1// 00000000ABD4: DF858018 0A10160C
	s_waitcnt vmcnt(0)                                         // 00000000ABDC: BF8C0F70
	v_cmp_eq_u64_e32 vcc, v[10:11], v[24:25]                   // 00000000ABE0: 7DD4310A
	s_or_b64 s[12:13], vcc, s[12:13]                           // 00000000ABE4: 878C0C6A
	v_mov_b64_e32 v[24:25], v[10:11]                           // 00000000ABE8: 7E30710A
	s_andn2_b64 exec, exec, s[12:13]                           // 00000000ABEC: 89FE0C7E
	s_cbranch_execnz 65520                                     // 00000000ABF0: BF89FFF0 <__ockl_dm_alloc+0x42b4>
	s_or_b64 exec, exec, s[14:15]                              // 00000000ABF4: 87FE0E7E
	s_mov_b64 s[14:15], -1                                     // 00000000ABF8: BE8E01C1
	v_mov_b64_e32 v[10:11], v[26:27]                           // 00000000ABFC: 7E14711A
	s_branch 64707                                             // 00000000AC00: BF82FCC3 <__ockl_dm_alloc+0x3610>
	s_mov_b64 s[14:15], 0                                      // 00000000AC04: BE8E0180
	s_branch 64705                                             // 00000000AC08: BF82FCC1 <__ockl_dm_alloc+0x3610>
	s_mov_b64 s[14:15], 0                                      // 00000000AC0C: BE8E0180
	v_mov_b64_e32 v[10:11], 0                                  // 00000000AC10: 7E147080
	s_branch 64702                                             // 00000000AC14: BF82FCBE <__ockl_dm_alloc+0x3610>
	s_branch 125                                               // 00000000AC18: BF82007D <__ockl_dm_alloc+0x4510>
	v_cmp_ne_u64_e64 s[6:7], 1, v[26:27]                       // 00000000AC1C: D0ED0006 00023481
	s_and_b64 vcc, exec, s[6:7]                                // 00000000AC24: 86EA067E
	s_cbranch_vccz 2                                           // 00000000AC28: BF860002 <__ockl_dm_alloc+0x4334>
	v_mov_b64_e32 v[64:65], v[26:27]                           // 00000000AC2C: 7E80711A
	s_branch 119                                               // 00000000AC30: BF820077 <__ockl_dm_alloc+0x4510>
	v_mbcnt_lo_u32_b32 v2, exec_lo, 0                          // 00000000AC34: D28C0002 0001007E
	v_mbcnt_hi_u32_b32 v2, exec_hi, v2                         // 00000000AC3C: D28D0002 0002047F
	v_cmp_eq_u32_e32 vcc, 0, v2                                // 00000000AC44: 7D940480
	s_and_saveexec_b64 s[10:11], vcc                           // 00000000AC48: BE8A206A
	s_cbranch_execz 103                                        // 00000000AC4C: BF880067 <__ockl_dm_alloc+0x44ec>
	global_load_dwordx2 v[2:3], v[50:51], off sc1              // 00000000AC50: DE548000 027F0032
	s_memrealtime s[12:13]                                     // 00000000AC58: C0940300 00000000
	s_waitcnt lgkmcnt(0)                                       // 00000000AC60: BF8CC07F
	v_mov_b32_e32 v10, s13                                     // 00000000AC64: 7E14020D
	s_waitcnt vmcnt(0)                                         // 00000000AC68: BF8C0F70
	v_sub_co_u32_e32 v2, vcc, s12, v2                          // 00000000AC6C: 3404040C
	s_nop 1                                                    // 00000000AC70: BF800001
	v_subb_co_u32_e32 v3, vcc, v10, v3, vcc                    // 00000000AC74: 3A06070A
	v_cmp_gt_u64_e32 vcc, s[74:75], v[2:3]                     // 00000000AC78: 7DD8044A
	s_and_b64 exec, exec, vcc                                  // 00000000AC7C: 86FE6A7E
	s_cbranch_execz 90                                         // 00000000AC80: BF88005A <__ockl_dm_alloc+0x44ec>
	s_memrealtime s[14:15]                                     // 00000000AC84: C0940380 00000000
	v_readfirstlane_b32 s12, v2                                // 00000000AC8C: 7E180502
	s_sub_i32 s12, 0x4e20, s12                                 // 00000000AC90: 818C0CFF 00004E20
	s_waitcnt lgkmcnt(0)                                       // 00000000AC98: BF8CC07F
	s_add_u32 s12, s12, s14                                    // 00000000AC9C: 800C0E0C
	s_addc_u32 s13, 0, s15                                     // 00000000ACA0: 820D0F80
	s_add_u32 s16, s14, 0x659                                  // 00000000ACA4: 8010FF0E 00000659
	s_addc_u32 s17, 0, s15                                     // 00000000ACAC: 82110F80
	v_mov_b64_e32 v[2:3], s[16:17]                             // 00000000ACB0: 7E047010
	v_cmp_le_u64_e32 vcc, s[12:13], v[2:3]                     // 00000000ACB4: 7DD6040C
	s_cbranch_vccnz 11                                         // 00000000ACB8: BF87000B <__ockl_dm_alloc+0x43e8>
	s_sleep 0x7f                                               // 00000000ACBC: BF8E007F
	s_memrealtime s[14:15]                                     // 00000000ACC0: C0940380 00000000
	s_waitcnt lgkmcnt(0)                                       // 00000000ACC8: BF8CC07F
	s_add_u32 s16, s14, 0x659                                  // 00000000ACCC: 8010FF0E 00000659
	s_addc_u32 s17, s15, 0                                     // 00000000ACD4: 8211800F
	s_branch 65525                                             // 00000000ACD8: BF82FFF5 <__ockl_dm_alloc+0x43b0>
	s_sleep 63                                                 // 00000000ACDC: BF8E003F
	s_memrealtime s[14:15]                                     // 00000000ACE0: C0940380 00000000
	s_waitcnt lgkmcnt(0)                                       // 00000000ACE8: BF8CC07F
	s_add_u32 s16, s14, 0x326                                  // 00000000ACEC: 8010FF0E 00000326
	s_addc_u32 s17, s15, 0                                     // 00000000ACF4: 8211800F
	v_mov_b64_e32 v[2:3], s[16:17]                             // 00000000ACF8: 7E047010
	v_cmp_le_u64_e32 vcc, s[12:13], v[2:3]                     // 00000000ACFC: 7DD6040C
	s_cbranch_vccz 65526                                       // 00000000AD00: BF86FFF6 <__ockl_dm_alloc+0x43dc>
	s_add_u32 s16, s14, 0x18c                                  // 00000000AD04: 8010FF0E 0000018C
	s_addc_u32 s17, s15, 0                                     // 00000000AD0C: 8211800F
	v_mov_b64_e32 v[2:3], s[16:17]                             // 00000000AD10: 7E047010
	v_cmp_le_u64_e32 vcc, s[12:13], v[2:3]                     // 00000000AD14: 7DD6040C
	s_cbranch_vccnz 14                                         // 00000000AD18: BF87000E <__ockl_dm_alloc+0x4454>
	s_sleep 31                                                 // 00000000AD1C: BF8E001F
	s_memrealtime s[14:15]                                     // 00000000AD20: C0940380 00000000
	s_waitcnt lgkmcnt(0)                                       // 00000000AD28: BF8CC07F
	s_add_u32 s16, s14, 0x18c                                  // 00000000AD2C: 8010FF0E 0000018C
	s_addc_u32 s17, s15, 0                                     // 00000000AD34: 8211800F
	v_mov_b64_e32 v[2:3], s[16:17]                             // 00000000AD38: 7E047010
	v_cmp_gt_u64_e32 vcc, s[12:13], v[2:3]                     // 00000000AD3C: 7DD8040C
	s_cbranch_vccnz 65526                                      // 00000000AD40: BF87FFF6 <__ockl_dm_alloc+0x441c>
	s_branch 3                                                 // 00000000AD44: BF820003 <__ockl_dm_alloc+0x4454>
	s_sleep 15                                                 // 00000000AD48: BF8E000F
	s_memrealtime s[14:15]                                     // 00000000AD4C: C0940380 00000000
	s_waitcnt lgkmcnt(0)                                       // 00000000AD54: BF8CC07F
	s_add_u32 s16, s14, 0xc0                                   // 00000000AD58: 8010FF0E 000000C0
	s_addc_u32 s17, s15, 0                                     // 00000000AD60: 8211800F
	v_mov_b64_e32 v[2:3], s[16:17]                             // 00000000AD64: 7E047010
	v_cmp_le_u64_e32 vcc, s[12:13], v[2:3]                     // 00000000AD68: 7DD6040C
	s_cbranch_vccz 65526                                       // 00000000AD6C: BF86FFF6 <__ockl_dm_alloc+0x4448>
	s_branch 3                                                 // 00000000AD70: BF820003 <__ockl_dm_alloc+0x4480>
	s_sleep 7                                                  // 00000000AD74: BF8E0007
	s_memrealtime s[14:15]                                     // 00000000AD78: C0940380 00000000
	s_waitcnt lgkmcnt(0)                                       // 00000000AD80: BF8CC07F
	s_add_u32 s16, s14, 0x59                                   // 00000000AD84: 8010FF0E 00000059
	s_addc_u32 s17, s15, 0                                     // 00000000AD8C: 8211800F
	v_mov_b64_e32 v[2:3], s[16:17]                             // 00000000AD90: 7E047010
	v_cmp_le_u64_e32 vcc, s[12:13], v[2:3]                     // 00000000AD94: 7DD6040C
	s_cbranch_vccz 65526                                       // 00000000AD98: BF86FFF6 <__ockl_dm_alloc+0x4474>
	s_branch 3                                                 // 00000000AD9C: BF820003 <__ockl_dm_alloc+0x44ac>
	s_sleep 3                                                  // 00000000ADA0: BF8E0003
	s_memrealtime s[14:15]                                     // 00000000ADA4: C0940380 00000000
	s_waitcnt lgkmcnt(0)                                       // 00000000ADAC: BF8CC07F
	s_add_u32 s16, s14, 38                                     // 00000000ADB0: 8010A60E
	s_addc_u32 s17, s15, 0                                     // 00000000ADB4: 8211800F
	v_mov_b64_e32 v[2:3], s[16:17]                             // 00000000ADB8: 7E047010
	v_cmp_le_u64_e32 vcc, s[12:13], v[2:3]                     // 00000000ADBC: 7DD6040C
	s_cbranch_vccz 65527                                       // 00000000ADC0: BF86FFF7 <__ockl_dm_alloc+0x44a0>
	v_mov_b64_e32 v[2:3], s[14:15]                             // 00000000ADC4: 7E04700E
	v_cmp_le_u64_e32 vcc, s[12:13], v[2:3]                     // 00000000ADC8: 7DD6040C
	s_cbranch_vccnz 7                                          // 00000000ADCC: BF870007 <__ockl_dm_alloc+0x44ec>
	s_sleep 1                                                  // 00000000ADD0: BF8E0001
	s_memrealtime s[14:15]                                     // 00000000ADD4: C0940380 00000000
	s_waitcnt lgkmcnt(0)                                       // 00000000ADDC: BF8CC07F
	v_mov_b64_e32 v[2:3], s[14:15]                             // 00000000ADE0: 7E04700E
	v_cmp_gt_u64_e32 vcc, s[12:13], v[2:3]                     // 00000000ADE4: 7DD8040C
	s_cbranch_vccnz 65529                                      // 00000000ADE8: BF87FFF9 <__ockl_dm_alloc+0x44d0>
	s_or_b64 exec, exec, s[10:11]                              // 00000000ADEC: 87FE0A7E
	v_mov_b32_e32 v2, s55                                      // 00000000ADF0: 7E040237
	s_and_saveexec_b64 s[10:11], s[4:5]                        // 00000000ADF4: BE8A2004
	s_cbranch_execz 2                                          // 00000000ADF8: BF880002 <__ockl_dm_alloc+0x4504>
	global_load_dword v2, v[30:31], off offset:2048 sc1        // 00000000ADFC: DE508800 027F001E
	s_or_b64 exec, exec, s[10:11]                              // 00000000AE04: 87FE0A7E
	s_waitcnt vmcnt(0)                                         // 00000000AE08: BF8C0F70
	v_readfirstlane_b32 s55, v2                                // 00000000AE0C: 7E6E0502
	s_and_b64 vcc, exec, s[6:7]                                // 00000000AE10: 86EA067E
	s_cbranch_vccz 63535                                       // 00000000AE14: BF86F82F <__ockl_dm_alloc+0x25d4>
	v_readfirstlane_b32 s10, v64                               // 00000000AE18: 7E140540
	v_readfirstlane_b32 s11, v65                               // 00000000AE1C: 7E160541
	s_cmp_eq_u64 s[10:11], 0                                   // 00000000AE20: BF12800A
	s_cbranch_scc1 217                                         // 00000000AE24: BF8500D9 <__ockl_dm_alloc+0x488c>
	v_mov_b32_e32 v2, 0                                        // 00000000AE28: 7E040280
	s_nop 1                                                    // 00000000AE2C: BF800001
	global_load_dwordx2 v[0:1], v2, s[10:11] offset:8 sc1      // 00000000AE30: DE548008 000A0002
	s_mov_b64 s[4:5], exec                                     // 00000000AE38: BE84017E
	v_mbcnt_lo_u32_b32 v10, exec_lo, 0                         // 00000000AE3C: D28C000A 0001007E
	v_mbcnt_hi_u32_b32 v10, s5, v10                            // 00000000AE44: D28D000A 00021405
	v_cmp_eq_u32_e32 vcc, 0, v10                               // 00000000AE4C: 7D941480
	s_waitcnt vmcnt(0)                                         // 00000000AE50: BF8C0F70
	global_load_dword v3, v[0:1], off                          // 00000000AE54: DC508000 037F0000
	s_waitcnt vmcnt(0)                                         // 00000000AE5C: BF8C0F70
	v_readfirstlane_b32 s16, v3                                // 00000000AE60: 7E200503
	s_and_saveexec_b64 s[6:7], vcc                             // 00000000AE64: BE86206A
	s_cbranch_execz 22                                         // 00000000AE68: BF880016 <__ockl_dm_alloc+0x45c4>
	s_mov_b64 s[14:15], exec                                   // 00000000AE6C: BE8E017E
	v_mbcnt_lo_u32_b32 v2, s14, 0                              // 00000000AE70: D28C0002 0001000E
	v_mbcnt_hi_u32_b32 v2, s15, v2                             // 00000000AE78: D28D0002 0002040F
	s_bcnt1_i32_b64 s17, s[4:5]                                // 00000000AE80: BE910D04
	v_cmp_eq_u32_e64 s[4:5], 0, v2                             // 00000000AE84: D0CA0004 00020480
	s_and_saveexec_b64 s[12:13], s[4:5]                        // 00000000AE8C: BE8C2004
	s_cbranch_execz 5                                          // 00000000AE90: BF880005 <__ockl_dm_alloc+0x45a8>
	s_bcnt1_i32_b64 s4, s[14:15]                               // 00000000AE94: BE840D0E
	s_mul_i32 s4, s17, s4                                      // 00000000AE98: 92040411
	v_mov_b32_e32 v3, s4                                       // 00000000AE9C: 7E060204
	global_atomic_add v3, v[0:1], v3, off offset:8 sc0         // 00000000AEA0: DD098008 037F0300
	s_or_b64 exec, exec, s[12:13]                              // 00000000AEA8: 87FE0C7E
	s_waitcnt vmcnt(0)                                         // 00000000AEAC: BF8C0F70
	v_readfirstlane_b32 s4, v3                                 // 00000000AEB0: 7E080503
	s_nop 1                                                    // 00000000AEB4: BF800001
	v_mov_b32_e32 v3, s4                                       // 00000000AEB8: 7E060204
	v_mad_u32_u24 v2, s17, v2, v3                              // 00000000AEBC: D1C30002 040E0411
	s_or_b64 exec, exec, s[6:7]                                // 00000000AEC4: 87FE067E
	s_mul_i32 s7, s16, 28                                      // 00000000AEC8: 92079C10
	s_getpc_b64 s[4:5]                                         // 00000000AECC: BE841C00
	s_add_u32 s4, s4, 0xffff5f30                               // 00000000AED0: 8004FF04 FFFF5F30
	s_addc_u32 s5, s5, -1                                      // 00000000AED8: 8205FF05 FFFFFFFF
	s_mul_hi_u32 s6, s16, 28                                   // 00000000AEE0: 96069C10
	s_add_u32 s12, s4, s7                                      // 00000000AEE4: 800C0704
	s_addc_u32 s13, s5, s6                                     // 00000000AEE8: 820D0605
	s_load_dword s6, s[12:13], 0x0                             // 00000000AEEC: C0020186 00000000
	v_readfirstlane_b32 s4, v2                                 // 00000000AEF4: 7E080502
	v_mov_b64_e32 v[2:3], 0                                    // 00000000AEF8: 7E047080
	s_waitcnt lgkmcnt(0)                                       // 00000000AEFC: BF8CC07F
	s_add_i32 s5, s6, 31                                       // 00000000AF00: 81059F06
	s_cmp_lt_u32 s5, 32                                        // 00000000AF04: BF0AA005
	s_cbranch_scc1 129                                         // 00000000AF08: BF850081 <__ockl_dm_alloc+0x4810>
	v_cvt_f32_u32_e32 v2, s6                                   // 00000000AF0C: 7E040C06
	s_lshr_b32 s22, s5, 5                                      // 00000000AF10: 8F168505
	v_add_lshl_u32 v3, s4, v10, 5                              // 00000000AF14: D1FE0003 02161404
	v_cvt_f32_u32_e32 v10, s22                                 // 00000000AF1C: 7E140C16
	v_rcp_iflag_f32_e32 v2, v2                                 // 00000000AF20: 7E044702
	s_sub_i32 s4, 0, s6                                        // 00000000AF24: 81840680
	s_lshr_b32 s5, s16, 1                                      // 00000000AF28: 8F058110
	v_rcp_iflag_f32_e32 v11, v10                               // 00000000AF2C: 7E16470A
	v_mul_f32_e32 v2, 0x4f7ffffe, v2                           // 00000000AF30: 0A0404FF 4F7FFFFE
	v_cvt_u32_f32_e32 v2, v2                                   // 00000000AF38: 7E040F02
	s_add_i32 s7, s5, 4                                        // 00000000AF3C: 81078405
	s_mov_b64 s[14:15], 0                                      // 00000000AF40: BE8E0180
	v_mul_lo_u32 v10, s4, v2                                   // 00000000AF44: D285000A 00020404
	v_mul_hi_u32 v10, v2, v10                                  // 00000000AF4C: D286000A 00021502
	v_add_u32_e32 v2, v2, v10                                  // 00000000AF54: 68041502
	v_mul_hi_u32 v2, v3, v2                                    // 00000000AF58: D2860002 00020503
	v_mul_lo_u32 v2, v2, s6                                    // 00000000AF60: D2850002 00000D02
	v_sub_u32_e32 v2, v3, v2                                   // 00000000AF68: 6A040503
	v_subrev_u32_e32 v3, s6, v2                                // 00000000AF6C: 6C060406
	v_cmp_le_u32_e64 s[4:5], s6, v2                            // 00000000AF70: D0CB0004 00020406
	s_nop 1                                                    // 00000000AF78: BF800001
	v_cndmask_b32_e64 v2, v2, v3, s[4:5]                       // 00000000AF7C: D1000002 00120702
	v_subrev_u32_e32 v3, s6, v2                                // 00000000AF84: 6C060406
	v_cmp_le_u32_e64 s[4:5], s6, v2                            // 00000000AF88: D0CB0004 00020406
	s_nop 1                                                    // 00000000AF90: BF800001
	v_cndmask_b32_e64 v2, v2, v3, s[4:5]                       // 00000000AF94: D1000002 00120702
	v_lshrrev_b32_e32 v10, 5, v2                               // 00000000AF9C: 20140485
	v_mul_f32_e32 v2, 0x4f7ffffe, v11                          // 00000000AFA0: 0A0416FF 4F7FFFFE
	s_lshl_b32 s4, 1, s7                                       // 00000000AFA8: 8E040781
	v_cvt_u32_f32_e32 v2, v2                                   // 00000000AFAC: 7E040F02
	s_bfe_i32 s5, s16, 0x10000                                 // 00000000AFB0: 9305FF10 00010000
	s_lshr_b32 s6, s4, 1                                       // 00000000AFB8: 8F068104
	s_and_b32 s23, s5, s6                                      // 00000000AFBC: 86170605
	s_add_i32 s23, s23, s4                                     // 00000000AFC0: 81170417
	s_sub_i32 s4, 0, s22                                       // 00000000AFC4: 81841680
	v_mul_lo_u32 v3, s4, v2                                    // 00000000AFC8: D2850003 00020404
	v_mul_hi_u32 v3, v2, v3                                    // 00000000AFD0: D2860003 00020702
	s_add_i32 s4, s22, -1                                      // 00000000AFD8: 8104C116
	v_add_u32_e32 v13, v2, v3                                  // 00000000AFDC: 681A0702
	v_mov_b64_e32 v[2:3], 0                                    // 00000000AFE0: 7E047080
	v_mov_b32_e32 v24, s4                                      // 00000000AFE4: 7E300204
	v_mov_b32_e32 v11, v12                                     // 00000000AFE8: 7E16030C
	v_lshl_add_u64 v[22:23], v[10:11], 2, v[0:1]               // 00000000AFEC: D2080016 0401050A
	global_load_dword v25, v[22:23], off offset:16 sc1         // 00000000AFF4: DE508010 197F0016
	s_mov_b64 s[18:19], -1                                     // 00000000AFFC: BE9201C1
	s_waitcnt vmcnt(0)                                         // 00000000B000: BF8C0F70
	v_cmp_ne_u32_e64 s[4:5], -1, v25                           // 00000000B004: D0CD0004 000232C1
	s_and_saveexec_b64 s[16:17], s[4:5]                        // 00000000B00C: BE902004
	s_cbranch_execz 30                                         // 00000000B010: BF88001E <__ockl_dm_alloc+0x478c>
	v_not_b32_e32 v11, v25                                     // 00000000B014: 7E165719
	v_ffbl_b32_e32 v25, v11                                    // 00000000B018: 7E325D0B
	v_lshlrev_b32_e64 v26, v25, 1                              // 00000000B01C: D112001A 00010319
	global_atomic_or v22, v[22:23], v26, off offset:16 sc0     // 00000000B024: DD258010 167F1A16
	v_mov_b32_e32 v11, 0                                       // 00000000B02C: 7E160280
	s_waitcnt vmcnt(0)                                         // 00000000B030: BF8C0F70
	v_and_b32_e32 v22, v22, v26                                // 00000000B034: 262C3516
	v_cmp_ne_u32_e64 s[4:5], 0, v22                            // 00000000B038: D0CD0004 00022C80
	v_cmp_eq_u32_e64 s[6:7], 0, v22                            // 00000000B040: D0CA0006 00022C80
	s_and_saveexec_b64 s[18:19], s[6:7]                        // 00000000B048: BE922006
	s_cbranch_execz 13                                         // 00000000B04C: BF88000D <__ockl_dm_alloc+0x4784>
	s_load_dword s20, s[12:13], 0xc                            // 00000000B050: C0020506 0000000C
	v_lshl_or_b32 v2, v10, 5, v25                              // 00000000B058: D2000002 04650B0A
	v_mov_b32_e32 v3, v12                                      // 00000000B060: 7E06030C
	v_mul_lo_u32 v2, v2, s23                                   // 00000000B064: D2850002 00002F02
	v_mov_b32_e32 v11, 2                                       // 00000000B06C: 7E160282
	s_waitcnt lgkmcnt(0)                                       // 00000000B070: BF8CC07F
	v_lshl_add_u64 v[22:23], v[0:1], 0, s[20:21]               // 00000000B074: D2080016 00510100
	v_lshl_add_u64 v[2:3], v[22:23], 0, v[2:3]                 // 00000000B07C: D2080002 04090116
	s_or_b64 exec, exec, s[18:19]                              // 00000000B084: 87FE127E
	s_orn2_b64 s[18:19], s[4:5], exec                          // 00000000B088: 8A927E04
	s_or_b64 exec, exec, s[16:17]                              // 00000000B08C: 87FE107E
	s_and_saveexec_b64 s[6:7], s[18:19]                        // 00000000B090: BE862012
	s_cbranch_execz 19                                         // 00000000B094: BF880013 <__ockl_dm_alloc+0x47e4>
	v_add_u32_e32 v10, 1, v10                                  // 00000000B098: 68141481
	v_mul_hi_u32 v11, v10, v13                                 // 00000000B09C: D286000B 00021B0A
	v_mul_lo_u32 v11, v11, s22                                 // 00000000B0A4: D285000B 00002D0B
	v_sub_u32_e32 v10, v10, v11                                // 00000000B0AC: 6A14170A
	v_subrev_u32_e32 v11, s22, v10                             // 00000000B0B0: 6C161416
	v_cmp_le_u32_e64 s[4:5], s22, v10                          // 00000000B0B4: D0CB0004 00021416
	s_nop 1                                                    // 00000000B0BC: BF800001
	v_cndmask_b32_e64 v10, v10, v11, s[4:5]                    // 00000000B0C0: D100000A 0012170A
	v_subrev_u32_e32 v11, s22, v10                             // 00000000B0C8: 6C161416
	v_cmp_le_u32_e64 s[4:5], s22, v10                          // 00000000B0CC: D0CB0004 00021416
	s_nop 1                                                    // 00000000B0D4: BF800001
	v_cndmask_b32_e64 v10, v10, v11, s[4:5]                    // 00000000B0D8: D100000A 0012170A
	v_mov_b32_e32 v11, 0                                       // 00000000B0E0: 7E160280
	s_or_b64 exec, exec, s[6:7]                                // 00000000B0E4: 87FE067E
	v_cmp_ne_u32_e64 s[4:5], 0, v11                            // 00000000B0E8: D0CD0004 00021680
	v_subrev_co_u32_e64 v24, s[6:7], 1, v24                    // 00000000B0F0: D11B0618 00023081
	s_or_b64 s[4:5], s[4:5], s[6:7]                            // 00000000B0F8: 87840604
	s_and_b64 s[4:5], exec, s[4:5]                             // 00000000B0FC: 8684047E
	s_or_b64 s[14:15], s[4:5], s[14:15]                        // 00000000B100: 878E0E04
	s_andn2_b64 exec, exec, s[14:15]                           // 00000000B104: 89FE0E7E
	s_cbranch_execnz 65463                                     // 00000000B108: BF89FFB7 <__ockl_dm_alloc+0x46e8>
	s_or_b64 exec, exec, s[14:15]                              // 00000000B10C: 87FE0E7E
	v_cmp_ne_u64_e64 s[4:5], 0, v[2:3]                         // 00000000B110: D0ED0004 00020480
	s_and_saveexec_b64 s[6:7], vcc                             // 00000000B118: BE86206A
	s_cbranch_execz 15                                         // 00000000B11C: BF88000F <__ockl_dm_alloc+0x485c>
	s_mov_b64 s[12:13], exec                                   // 00000000B120: BE8C017E
	v_mbcnt_lo_u32_b32 v0, s12, 0                              // 00000000B124: D28C0000 0001000C
	v_mbcnt_hi_u32_b32 v0, s13, v0                             // 00000000B12C: D28D0000 0002000D
	v_cmp_eq_u32_e32 vcc, 0, v0                                // 00000000B134: 7D940080
	s_and_b64 s[14:15], exec, vcc                              // 00000000B138: 868E6A7E
	s_mov_b64 exec, s[14:15]                                   // 00000000B13C: BEFE010E
	s_cbranch_execz 6                                          // 00000000B140: BF880006 <__ockl_dm_alloc+0x485c>
	s_bcnt1_i32_b64 s4, s[4:5]                                 // 00000000B144: BE840D04
	s_bcnt1_i32_b64 s5, s[12:13]                               // 00000000B148: BE850D0C
	s_mul_i32 s4, s4, s5                                       // 00000000B14C: 92040504
	v_mov_b32_e32 v0, s4                                       // 00000000B150: 7E000204
	global_atomic_add v12, v0, s[10:11] offset:16              // 00000000B154: DD088010 000A000C
	s_or_b64 exec, exec, s[6:7]                                // 00000000B15C: 87FE067E
	v_mov_b64_e32 v[0:1], 0                                    // 00000000B160: 7E007080
	v_cmp_ne_u64_e32 vcc, 0, v[2:3]                            // 00000000B164: 7DDA0480
	s_mov_b64 s[4:5], -1                                       // 00000000B168: BE8401C1
	v_mov_b32_e32 v10, 1                                       // 00000000B16C: 7E140281
	s_and_saveexec_b64 s[6:7], vcc                             // 00000000B170: BE86206A
	v_mov_b32_e32 v10, 0                                       // 00000000B174: 7E140280
	s_xor_b64 s[4:5], exec, -1                                 // 00000000B178: 8884C17E
	v_mov_b64_e32 v[0:1], v[2:3]                               // 00000000B17C: 7E007102
	v_mov_b32_e32 v103, 0                                      // 00000000B180: 7ECE0280
	s_or_b64 exec, exec, s[6:7]                                // 00000000B184: 87FE067E
	s_branch 3                                                 // 00000000B188: BF820003 <__ockl_dm_alloc+0x4898>
	s_mov_b64 s[4:5], 0                                        // 00000000B18C: BE840180
	v_mov_b32_e32 v10, 0                                       // 00000000B190: 7E140280
	v_mov_b32_e32 v103, 0                                      // 00000000B194: 7ECE0280
	s_and_b64 s[4:5], s[4:5], exec                             // 00000000B198: 86847E04
	s_or_b64 exec, exec, s[88:89]                              // 00000000B19C: 87FE587E
	v_cndmask_b32_e64 v2, 0, 1, s[4:5]                         // 00000000B1A0: D1000002 00110280
	v_cmp_ne_u32_e32 vcc, 0, v2                                // 00000000B1A8: 7D9A0480
	s_cbranch_vccnz 61069                                      // 00000000B1AC: BF87EE8D <__ockl_dm_alloc+0x2e4>
	s_or_b64 exec, exec, s[78:79]                              // 00000000B1B0: 87FE4E7E
	s_or_b64 exec, exec, s[76:77]                              // 00000000B1B4: 87FE4C7E
	v_cmp_ne_u32_e32 vcc, 0, v103                              // 00000000B1B8: 7D9ACE80
	s_cbranch_vccnz 61053                                      // 00000000B1BC: BF87EE7D <__ockl_dm_alloc+0x2b4>
	s_andn2_saveexec_b64 s[2:3], s[26:27]                      // 00000000B1C0: BE82231A
	s_cbranch_execz 334                                        // 00000000B1C4: BF88014E <__ockl_dm_alloc+0x4e00>
	s_load_dwordx2 s[4:5], s[8:9], 0x50                        // 00000000B1C8: C0060104 00000050
	v_mbcnt_hi_u32_b32 v10, -1, v4                             // 00000000B1D0: D28D000A 000208C1
	v_mov_b64_e32 v[0:1], 0                                    // 00000000B1D8: 7E007080
	v_readfirstlane_b32 s0, v10                                // 00000000B1DC: 7E00050A
	s_nop 1                                                    // 00000000B1E0: BF800001
	v_cmp_eq_u32_e64 s[0:1], s0, v10                           // 00000000B1E4: D0CA0000 00021400
	s_and_saveexec_b64 s[6:7], s[0:1]                          // 00000000B1EC: BE862000
	s_cbranch_execz 66                                         // 00000000B1F0: BF880042 <__ockl_dm_alloc+0x49fc>
	v_mov_b32_e32 v4, 0                                        // 00000000B1F4: 7E080280
	s_waitcnt lgkmcnt(0)                                       // 00000000B1F8: BF8CC07F
	global_load_dwordx2 v[8:9], v4, s[4:5] offset:24 sc0 sc1   // 00000000B1FC: DE558018 08040004
	s_waitcnt vmcnt(0)                                         // 00000000B204: BF8C0F70
	buffer_inv sc0 sc1                                         // 00000000B208: E0A4C000 00000000
	global_load_dwordx2 v[0:1], v4, s[4:5] offset:40           // 00000000B210: DC548028 00040004
	global_load_dwordx2 v[6:7], v4, s[4:5]                     // 00000000B218: DC548000 06040004
	s_waitcnt vmcnt(1)                                         // 00000000B220: BF8C0F71
	v_and_b32_e32 v0, v0, v8                                   // 00000000B224: 26001100
	v_and_b32_e32 v1, v1, v9                                   // 00000000B228: 26021301
	v_mul_lo_u32 v1, v1, 24                                    // 00000000B22C: D2850001 00013101
	v_mul_hi_u32 v5, v0, 24                                    // 00000000B234: D2860005 00013100
	v_add_u32_e32 v1, v5, v1                                   // 00000000B23C: 68020305
	v_mul_lo_u32 v0, v0, 24                                    // 00000000B240: D2850000 00013100
	s_waitcnt vmcnt(0)                                         // 00000000B248: BF8C0F70
	v_lshl_add_u64 v[0:1], v[6:7], 0, v[0:1]                   // 00000000B24C: D2080000 04010106
	global_load_dwordx2 v[6:7], v[0:1], off sc0 sc1            // 00000000B254: DE558000 067F0000
	s_waitcnt vmcnt(0)                                         // 00000000B25C: BF8C0F70
	global_atomic_cmpswap_x2 v[0:1], v4, v[6:9], s[4:5] offset:24 sc0 sc1// 00000000B260: DF858018 00040604
	s_waitcnt vmcnt(0)                                         // 00000000B268: BF8C0F70
	buffer_inv sc0 sc1                                         // 00000000B26C: E0A4C000 00000000
	v_cmp_ne_u64_e32 vcc, v[0:1], v[8:9]                       // 00000000B274: 7DDA1100
	s_and_saveexec_b64 s[10:11], vcc                           // 00000000B278: BE8A206A
	s_cbranch_execz 30                                         // 00000000B27C: BF88001E <__ockl_dm_alloc+0x49f8>
	s_mov_b64 s[12:13], 0                                      // 00000000B280: BE8C0180
	s_sleep 1                                                  // 00000000B284: BF8E0001
	global_load_dwordx2 v[6:7], v4, s[4:5] offset:40           // 00000000B288: DC548028 06040004
	global_load_dwordx2 v[12:13], v4, s[4:5]                   // 00000000B290: DC548000 0C040004
	v_mov_b64_e32 v[8:9], v[0:1]                               // 00000000B298: 7E107100
	s_waitcnt vmcnt(1)                                         // 00000000B29C: BF8C0F71
	v_and_b32_e32 v0, v6, v8                                   // 00000000B2A0: 26001106
	s_waitcnt vmcnt(0)                                         // 00000000B2A4: BF8C0F70
	v_mad_u64_u32 v[0:1], s[14:15], v0, 24, v[12:13]           // 00000000B2A8: D1E80E00 04313100
	v_and_b32_e32 v5, v7, v9                                   // 00000000B2B0: 260A1307
	v_mov_b32_e32 v6, v1                                       // 00000000B2B4: 7E0C0301
	v_mad_u64_u32 v[6:7], s[14:15], v5, 24, v[6:7]             // 00000000B2B8: D1E80E06 04193105
	v_mov_b32_e32 v1, v6                                       // 00000000B2C0: 7E020306
	global_load_dwordx2 v[6:7], v[0:1], off sc0 sc1            // 00000000B2C4: DE558000 067F0000
	s_waitcnt vmcnt(0)                                         // 00000000B2CC: BF8C0F70
	global_atomic_cmpswap_x2 v[0:1], v4, v[6:9], s[4:5] offset:24 sc0 sc1// 00000000B2D0: DF858018 00040604
	s_waitcnt vmcnt(0)                                         // 00000000B2D8: BF8C0F70
	buffer_inv sc0 sc1                                         // 00000000B2DC: E0A4C000 00000000
	v_cmp_eq_u64_e32 vcc, v[0:1], v[8:9]                       // 00000000B2E4: 7DD41100
	s_or_b64 s[12:13], vcc, s[12:13]                           // 00000000B2E8: 878C0C6A
	s_andn2_b64 exec, exec, s[12:13]                           // 00000000B2EC: 89FE0C7E
	s_cbranch_execnz 65508                                     // 00000000B2F0: BF89FFE4 <__ockl_dm_alloc+0x4984>
	s_or_b64 exec, exec, s[12:13]                              // 00000000B2F4: 87FE0C7E
	s_or_b64 exec, exec, s[10:11]                              // 00000000B2F8: 87FE0A7E
	s_or_b64 exec, exec, s[6:7]                                // 00000000B2FC: 87FE067E
	v_mov_b32_e32 v11, 0                                       // 00000000B300: 7E160280
	s_waitcnt lgkmcnt(0)                                       // 00000000B304: BF8CC07F
	global_load_dwordx2 v[8:9], v11, s[4:5] offset:40          // 00000000B308: DC548028 0804000B
	global_load_dwordx4 v[4:7], v11, s[4:5]                    // 00000000B310: DC5C8000 0404000B
	v_readfirstlane_b32 s7, v1                                 // 00000000B318: 7E0E0501
	v_readfirstlane_b32 s6, v0                                 // 00000000B31C: 7E0C0500
	s_mov_b64 s[10:11], exec                                   // 00000000B320: BE8A017E
	s_waitcnt vmcnt(1)                                         // 00000000B324: BF8C0F71
	v_readfirstlane_b32 s12, v8                                // 00000000B328: 7E180508
	v_readfirstlane_b32 s13, v9                                // 00000000B32C: 7E1A0509
	s_and_b64 s[12:13], s[12:13], s[6:7]                       // 00000000B330: 868C060C
	s_mul_i32 s14, s13, 24                                     // 00000000B334: 920E980D
	s_mul_hi_u32 s15, s12, 24                                  // 00000000B338: 960F980C
	s_add_i32 s15, s15, s14                                    // 00000000B33C: 810F0E0F
	s_mul_i32 s14, s12, 24                                     // 00000000B340: 920E980C
	s_waitcnt vmcnt(0)                                         // 00000000B344: BF8C0F70
	v_lshl_add_u64 v[8:9], v[4:5], 0, s[14:15]                 // 00000000B348: D2080008 00390104
	s_and_saveexec_b64 s[14:15], s[0:1]                        // 00000000B350: BE8E2000
	s_cbranch_execz 5                                          // 00000000B354: BF880005 <__ockl_dm_alloc+0x4a6c>
	v_mov_b64_e32 v[12:13], s[10:11]                           // 00000000B358: 7E18700A
	v_mov_b32_e32 v14, 3                                       // 00000000B35C: 7E1C0283
	v_mov_b32_e32 v15, 1                                       // 00000000B360: 7E1E0281
	global_store_dwordx4 v[8:9], v[12:15], off offset:8        // 00000000B364: DC7C8008 007F0C08
	s_or_b64 exec, exec, s[14:15]                              // 00000000B36C: 87FE0E7E
	s_lshl_b64 s[10:11], s[12:13], 12                          // 00000000B370: 8E8A8C0C
	v_lshl_add_u64 v[6:7], v[6:7], 0, s[10:11]                 // 00000000B374: D2080006 00290106
	s_mov_b32 s12, 0                                           // 00000000B37C: BE8C0080
	v_lshlrev_b32_e32 v10, 6, v10                              // 00000000B380: 24141486
	v_mov_b32_e32 v0, v11                                      // 00000000B384: 7E00030B
	v_mov_b32_e32 v1, v11                                      // 00000000B388: 7E02030B
	v_readfirstlane_b32 s10, v6                                // 00000000B38C: 7E140506
	v_readfirstlane_b32 s11, v7                                // 00000000B390: 7E160507
	s_mov_b32 s13, s12                                         // 00000000B394: BE8D000C
	s_mov_b32 s14, s12                                         // 00000000B398: BE8E000C
	s_mov_b32 s15, s12                                         // 00000000B39C: BE8F000C
	s_nop 1                                                    // 00000000B3A0: BF800001
	global_store_dwordx4 v10, v[0:3], s[10:11]                 // 00000000B3A4: DC7C8000 000A000A
	s_nop 1                                                    // 00000000B3AC: BF800001
	v_mov_b64_e32 v[0:1], s[12:13]                             // 00000000B3B0: 7E00700C
	v_mov_b64_e32 v[2:3], s[14:15]                             // 00000000B3B4: 7E04700E
	global_store_dwordx4 v10, v[0:3], s[10:11] offset:16       // 00000000B3B8: DC7C8010 000A000A
	global_store_dwordx4 v10, v[0:3], s[10:11] offset:32       // 00000000B3C0: DC7C8020 000A000A
	global_store_dwordx4 v10, v[0:3], s[10:11] offset:48       // 00000000B3C8: DC7C8030 000A000A
	s_and_saveexec_b64 s[10:11], s[0:1]                        // 00000000B3D0: BE8A2000
	s_cbranch_execz 85                                         // 00000000B3D4: BF880055 <__ockl_dm_alloc+0x4c2c>
	v_mov_b32_e32 v12, 0                                       // 00000000B3D8: 7E180280
	global_load_dwordx2 v[16:17], v12, s[4:5] offset:32 sc0 sc1// 00000000B3DC: DE558020 1004000C
	global_load_dwordx2 v[0:1], v12, s[4:5] offset:40          // 00000000B3E4: DC548028 0004000C
	v_mov_b32_e32 v14, s6                                      // 00000000B3EC: 7E1C0206
	v_mov_b32_e32 v15, s7                                      // 00000000B3F0: 7E1E0207
	s_waitcnt vmcnt(0)                                         // 00000000B3F4: BF8C0F70
	v_and_b32_e32 v0, s6, v0                                   // 00000000B3F8: 26000006
	v_and_b32_e32 v1, s7, v1                                   // 00000000B3FC: 26020207
	v_mul_lo_u32 v1, v1, 24                                    // 00000000B400: D2850001 00013101
	v_mul_hi_u32 v2, v0, 24                                    // 00000000B408: D2860002 00013100
	v_mul_lo_u32 v0, v0, 24                                    // 00000000B410: D2850000 00013100
	v_add_u32_e32 v1, v2, v1                                   // 00000000B418: 68020302
	v_lshl_add_u64 v[4:5], v[4:5], 0, v[0:1]                   // 00000000B41C: D2080004 04010104
	global_store_dwordx2 v[4:5], v[16:17], off                 // 00000000B424: DC748000 007F1004
	buffer_wbl2 sc0 sc1                                        // 00000000B42C: E0A0C000 00000000
	s_waitcnt vmcnt(0)                                         // 00000000B434: BF8C0F70
	global_atomic_cmpswap_x2 v[2:3], v12, v[14:17], s[4:5] offset:32 sc0 sc1// 00000000B438: DF858020 02040E0C
	s_waitcnt vmcnt(0)                                         // 00000000B440: BF8C0F70
	v_cmp_ne_u64_e32 vcc, v[2:3], v[16:17]                     // 00000000B444: 7DDA2102
	s_and_saveexec_b64 s[12:13], vcc                           // 00000000B448: BE8C206A
	s_cbranch_execz 17                                         // 00000000B44C: BF880011 <__ockl_dm_alloc+0x4b94>
	s_mov_b64 s[14:15], 0                                      // 00000000B450: BE8E0180
	s_sleep 1                                                  // 00000000B454: BF8E0001
	global_store_dwordx2 v[4:5], v[2:3], off                   // 00000000B458: DC748000 007F0204
	v_mov_b32_e32 v0, s6                                       // 00000000B460: 7E000206
	v_mov_b32_e32 v1, s7                                       // 00000000B464: 7E020207
	buffer_wbl2 sc0 sc1                                        // 00000000B468: E0A0C000 00000000
	s_waitcnt vmcnt(0)                                         // 00000000B470: BF8C0F70
	global_atomic_cmpswap_x2 v[0:1], v12, v[0:3], s[4:5] offset:32 sc0 sc1// 00000000B474: DF858020 0004000C
	s_waitcnt vmcnt(0)                                         // 00000000B47C: BF8C0F70
	v_cmp_eq_u64_e32 vcc, v[0:1], v[2:3]                       // 00000000B480: 7DD40500
	s_or_b64 s[14:15], vcc, s[14:15]                           // 00000000B484: 878E0E6A
	v_mov_b64_e32 v[2:3], v[0:1]                               // 00000000B488: 7E047100
	s_andn2_b64 exec, exec, s[14:15]                           // 00000000B48C: 89FE0E7E
	s_cbranch_execnz 65520                                     // 00000000B490: BF89FFF0 <__ockl_dm_alloc+0x4b54>
	s_or_b64 exec, exec, s[12:13]                              // 00000000B494: 87FE0C7E
	v_mov_b32_e32 v3, 0                                        // 00000000B498: 7E060280
	global_load_dwordx2 v[0:1], v3, s[4:5] offset:16           // 00000000B49C: DC548010 00040003
	s_mov_b64 s[12:13], exec                                   // 00000000B4A4: BE8C017E
	v_mbcnt_lo_u32_b32 v2, s12, 0                              // 00000000B4A8: D28C0002 0001000C
	v_mbcnt_hi_u32_b32 v2, s13, v2                             // 00000000B4B0: D28D0002 0002040D
	v_cmp_eq_u32_e32 vcc, 0, v2                                // 00000000B4B8: 7D940480
	s_and_saveexec_b64 s[14:15], vcc                           // 00000000B4BC: BE8E206A
	s_cbranch_execz 7                                          // 00000000B4C0: BF880007 <__ockl_dm_alloc+0x4be0>
	s_bcnt1_i32_b64 s12, s[12:13]                              // 00000000B4C4: BE8C0D0C
	v_mov_b32_e32 v2, s12                                      // 00000000B4C8: 7E04020C
	buffer_wbl2 sc0 sc1                                        // 00000000B4CC: E0A0C000 00000000
	s_waitcnt vmcnt(0)                                         // 00000000B4D4: BF8C0F70
	global_atomic_add_x2 v[0:1], v[2:3], off offset:8 sc1      // 00000000B4D8: DF888008 007F0200
	s_or_b64 exec, exec, s[14:15]                              // 00000000B4E0: 87FE0E7E
	s_waitcnt vmcnt(0)                                         // 00000000B4E4: BF8C0F70
	global_load_dwordx2 v[2:3], v[0:1], off offset:16          // 00000000B4E8: DC548010 027F0000
	s_waitcnt vmcnt(0)                                         // 00000000B4F0: BF8C0F70
	v_cmp_eq_u64_e32 vcc, 0, v[2:3]                            // 00000000B4F4: 7DD40480
	s_cbranch_vccnz 12                                         // 00000000B4F8: BF87000C <__ockl_dm_alloc+0x4c2c>
	global_load_dword v0, v[0:1], off offset:24                // 00000000B4FC: DC508018 007F0000
	v_mov_b32_e32 v1, 0                                        // 00000000B504: 7E020280
	s_waitcnt vmcnt(0)                                         // 00000000B508: BF8C0F70
	v_readfirstlane_b32 s12, v0                                // 00000000B50C: 7E180500
	s_and_b32 m0, s12, 0xffffff                                // 00000000B510: 867CFF0C 00FFFFFF
	buffer_wbl2 sc0 sc1                                        // 00000000B518: E0A0C000 00000000
	global_store_dwordx2 v[2:3], v[0:1], off sc0 sc1           // 00000000B520: DE758000 007F0002
	s_sendmsg sendmsg(MSG_INTERRUPT)                           // 00000000B528: BF900001
	s_or_b64 exec, exec, s[10:11]                              // 00000000B52C: 87FE0A7E
	v_lshl_add_u64 v[0:1], v[6:7], 0, v[10:11]                 // 00000000B530: D2080000 04290106
	v_mov_b32_e32 v2, 1                                        // 00000000B538: 7E040281
	s_and_saveexec_b64 s[10:11], s[0:1]                        // 00000000B53C: BE8A2000
	s_cbranch_execz 6                                          // 00000000B540: BF880006 <__ockl_dm_alloc+0x4c5c>
	global_load_dword v2, v[8:9], off offset:20 sc0 sc1        // 00000000B544: DE518014 027F0008
	s_waitcnt vmcnt(0)                                         // 00000000B54C: BF8C0F70
	buffer_inv sc0 sc1                                         // 00000000B550: E0A4C000 00000000
	v_and_b32_e32 v2, 1, v2                                    // 00000000B558: 26040481
	s_or_b64 exec, exec, s[10:11]                              // 00000000B55C: 87FE0A7E
	v_readfirstlane_b32 s10, v2                                // 00000000B560: 7E140502
	s_cmp_eq_u32 s10, 0                                        // 00000000B564: BF06800A
	s_cbranch_scc1 3                                           // 00000000B568: BF850003 <__ockl_dm_alloc+0x4c78>
	s_mov_b64 s[10:11], 0                                      // 00000000B56C: BE8A0180
	s_sleep 1                                                  // 00000000B570: BF8E0001
	s_branch 1                                                 // 00000000B574: BF820001 <__ockl_dm_alloc+0x4c7c>
	s_mov_b64 s[10:11], -1                                     // 00000000B578: BE8A01C1
	s_andn2_b64 vcc, exec, s[10:11]                            // 00000000B57C: 89EA0A7E
	s_cbranch_vccnz 65517                                      // 00000000B580: BF87FFED <__ockl_dm_alloc+0x4c38>
	global_load_dwordx2 v[0:1], v[0:1], off                    // 00000000B584: DC548000 007F0000
	s_and_saveexec_b64 s[10:11], s[0:1]                        // 00000000B58C: BE8A2000
	s_cbranch_execz 55                                         // 00000000B590: BF880037 <__ockl_dm_alloc+0x4d70>
	v_mov_b32_e32 v8, 0                                        // 00000000B594: 7E100280
	global_load_dwordx2 v[2:3], v8, s[4:5] offset:40           // 00000000B598: DC548028 02040008
	global_load_dwordx2 v[12:13], v8, s[4:5] offset:24 sc0 sc1 // 00000000B5A0: DE558018 0C040008
	global_load_dwordx2 v[4:5], v8, s[4:5]                     // 00000000B5A8: DC548000 04040008
	s_waitcnt vmcnt(2)                                         // 00000000B5B0: BF8C0F72
	v_readfirstlane_b32 s12, v2                                // 00000000B5B4: 7E180502
	v_readfirstlane_b32 s13, v3                                // 00000000B5B8: 7E1A0503
	s_add_u32 s14, s12, 1                                      // 00000000B5BC: 800E810C
	s_addc_u32 s15, s13, 0                                     // 00000000B5C0: 820F800D
	s_add_u32 s0, s14, s6                                      // 00000000B5C4: 8000060E
	s_addc_u32 s1, s15, s7                                     // 00000000B5C8: 8201070F
	s_cmp_eq_u64 s[0:1], 0                                     // 00000000B5CC: BF128000
	s_cselect_b32 s1, s15, s1                                  // 00000000B5D0: 8501010F
	s_cselect_b32 s0, s14, s0                                  // 00000000B5D4: 8500000E
	s_and_b64 s[6:7], s[0:1], s[12:13]                         // 00000000B5D8: 86860C00
	s_mul_i32 s7, s7, 24                                       // 00000000B5DC: 92079807
	s_mul_hi_u32 s12, s6, 24                                   // 00000000B5E0: 960C9806
	s_mul_i32 s6, s6, 24                                       // 00000000B5E4: 92069806
	s_add_i32 s7, s12, s7                                      // 00000000B5E8: 8107070C
	s_waitcnt vmcnt(0)                                         // 00000000B5EC: BF8C0F70
	v_lshl_add_u64 v[6:7], v[4:5], 0, s[6:7]                   // 00000000B5F0: D2080006 00190104
	v_mov_b32_e32 v10, s0                                      // 00000000B5F8: 7E140200
	global_store_dwordx2 v[6:7], v[12:13], off                 // 00000000B5FC: DC748000 007F0C06
	v_mov_b32_e32 v11, s1                                      // 00000000B604: 7E160201
	buffer_wbl2 sc0 sc1                                        // 00000000B608: E0A0C000 00000000
	s_waitcnt vmcnt(0)                                         // 00000000B610: BF8C0F70
	global_atomic_cmpswap_x2 v[4:5], v8, v[10:13], s[4:5] offset:24 sc0 sc1// 00000000B614: DF858018 04040A08
	s_mov_b64 s[6:7], 0                                        // 00000000B61C: BE860180
	s_waitcnt vmcnt(0)                                         // 00000000B620: BF8C0F70
	v_cmp_ne_u64_e32 vcc, v[4:5], v[12:13]                     // 00000000B624: 7DDA1904
	s_and_b64 exec, exec, vcc                                  // 00000000B628: 86FE6A7E
	s_cbranch_execz 16                                         // 00000000B62C: BF880010 <__ockl_dm_alloc+0x4d70>
	s_sleep 1                                                  // 00000000B630: BF8E0001
	global_store_dwordx2 v[6:7], v[4:5], off                   // 00000000B634: DC748000 007F0406
	v_mov_b32_e32 v2, s0                                       // 00000000B63C: 7E040200
	v_mov_b32_e32 v3, s1                                       // 00000000B640: 7E060201
	buffer_wbl2 sc0 sc1                                        // 00000000B644: E0A0C000 00000000
	s_waitcnt vmcnt(0)                                         // 00000000B64C: BF8C0F70
	global_atomic_cmpswap_x2 v[2:3], v8, v[2:5], s[4:5] offset:24 sc0 sc1// 00000000B650: DF858018 02040208
	s_waitcnt vmcnt(0)                                         // 00000000B658: BF8C0F70
	v_cmp_eq_u64_e32 vcc, v[2:3], v[4:5]                       // 00000000B65C: 7DD40902
	s_or_b64 s[6:7], vcc, s[6:7]                               // 00000000B660: 8786066A
	v_mov_b64_e32 v[4:5], v[2:3]                               // 00000000B664: 7E087102
	s_andn2_b64 exec, exec, s[6:7]                             // 00000000B668: 89FE067E
	s_cbranch_execnz 65520                                     // 00000000B66C: BF89FFF0 <__ockl_dm_alloc+0x4d30>
	s_or_b64 exec, exec, s[10:11]                              // 00000000B670: 87FE0A7E
	s_waitcnt vmcnt(0)                                         // 00000000B674: BF8C0F70
	v_cmp_ne_u64_e32 vcc, 0, v[0:1]                            // 00000000B678: 7DDA0080
	s_and_saveexec_b64 s[0:1], vcc                             // 00000000B67C: BE80206A
	s_cbranch_execz 30                                         // 00000000B680: BF88001E <__ockl_dm_alloc+0x4dfc>
	s_mov_b64 s[4:5], exec                                     // 00000000B684: BE84017E
	v_mbcnt_lo_u32_b32 v2, exec_lo, 0                          // 00000000B688: D28C0002 0001007E
	v_mbcnt_hi_u32_b32 v2, s5, v2                              // 00000000B690: D28D0002 00020405
	v_cmp_eq_u32_e32 vcc, 0, v2                                // 00000000B698: 7D940480
	s_and_b64 s[6:7], exec, vcc                                // 00000000B69C: 86866A7E
	s_mov_b64 exec, s[6:7]                                     // 00000000B6A0: BEFE0106
	s_cbranch_execz 21                                         // 00000000B6A4: BF880015 <__ockl_dm_alloc+0x4dfc>
	s_mov_b64 s[6:7], exec                                     // 00000000B6A8: BE86017E
	v_mbcnt_lo_u32_b32 v2, s6, 0                               // 00000000B6AC: D28C0002 00010006
	v_mbcnt_hi_u32_b32 v2, s7, v2                              // 00000000B6B4: D28D0002 00020407
	v_cmp_eq_u32_e32 vcc, 0, v2                                // 00000000B6BC: 7D940480
	s_and_b64 s[10:11], exec, vcc                              // 00000000B6C0: 868A6A7E
	s_mov_b64 exec, s[10:11]                                   // 00000000B6C4: BEFE010A
	s_cbranch_execz 12                                         // 00000000B6C8: BF88000C <__ockl_dm_alloc+0x4dfc>
	s_bcnt1_i32_b64 s10, s[4:5]                                // 00000000B6CC: BE8A0D04
	s_load_dwordx2 s[4:5], s[8:9], 0x60                        // 00000000B6D0: C0060104 00000060
	s_bcnt1_i32_b64 s6, s[6:7]                                 // 00000000B6D8: BE860D06
	s_mul_i32 s10, s10, s6                                     // 00000000B6DC: 920A060A
	v_mov_b32_e32 v2, s10                                      // 00000000B6E0: 7E04020A
	v_mov_b32_e32 v3, 0                                        // 00000000B6E4: 7E060280
	v_mov_b32_e32 v4, 0x1a000                                  // 00000000B6E8: 7E0802FF 0001A000
	s_waitcnt lgkmcnt(0)                                       // 00000000B6F0: BF8CC07F
	global_atomic_add_x2 v4, v[2:3], s[4:5] offset:2184        // 00000000B6F4: DD888888 00040204
	s_or_b64 exec, exec, s[0:1]                                // 00000000B6FC: 87FE007E
	s_or_b64 exec, exec, s[2:3]                                // 00000000B700: 87FE027E
	s_or_b64 exec, exec, s[24:25]                              // 00000000B704: 87FE187E
	v_readlane_b32 s30, v40, 21                                // 00000000B708: D289001E 00012B28
	v_readlane_b32 s31, v40, 22                                // 00000000B710: D289001F 00012D28
	v_readlane_b32 s70, v40, 20                                // 00000000B718: D2890046 00012928
	v_readlane_b32 s69, v40, 19                                // 00000000B720: D2890045 00012728
	v_readlane_b32 s68, v40, 18                                // 00000000B728: D2890044 00012528
	v_readlane_b32 s67, v40, 17                                // 00000000B730: D2890043 00012328
	v_readlane_b32 s66, v40, 16                                // 00000000B738: D2890042 00012128
	v_readlane_b32 s65, v40, 15                                // 00000000B740: D2890041 00011F28
	v_readlane_b32 s64, v40, 14                                // 00000000B748: D2890040 00011D28
	v_readlane_b32 s55, v40, 13                                // 00000000B750: D2890037 00011B28
	v_readlane_b32 s54, v40, 12                                // 00000000B758: D2890036 00011928
	v_readlane_b32 s53, v40, 11                                // 00000000B760: D2890035 00011728
	v_readlane_b32 s52, v40, 10                                // 00000000B768: D2890034 00011528
	v_readlane_b32 s51, v40, 9                                 // 00000000B770: D2890033 00011328
	v_readlane_b32 s50, v40, 8                                 // 00000000B778: D2890032 00011128
	v_readlane_b32 s49, v40, 7                                 // 00000000B780: D2890031 00010F28
	v_readlane_b32 s48, v40, 6                                 // 00000000B788: D2890030 00010D28
	v_readlane_b32 s39, v40, 5                                 // 00000000B790: D2890027 00010B28
	v_readlane_b32 s38, v40, 4                                 // 00000000B798: D2890026 00010928
	v_readlane_b32 s37, v40, 3                                 // 00000000B7A0: D2890025 00010728
	v_readlane_b32 s36, v40, 2                                 // 00000000B7A8: D2890024 00010528
	v_readlane_b32 s35, v40, 1                                 // 00000000B7B0: D2890023 00010328
	v_readlane_b32 s34, v40, 0                                 // 00000000B7B8: D2890022 00010128
	s_or_saveexec_b64 s[0:1], -1                               // 00000000B7C0: BE8021C1
	scratch_load_dword v40, off, s32                           // 00000000B7C4: DC504000 28200000
	s_mov_b64 exec, s[0:1]                                     // 00000000B7CC: BEFE0100
	s_waitcnt vmcnt(0) lgkmcnt(0)                              // 00000000B7D0: BF8C0070
	s_setpc_b64 s[30:31]                                       // 00000000B7D4: BE801D1E

000000000000b7d8 <__ockl_dm_dealloc>:
	s_waitcnt vmcnt(0) expcnt(0) lgkmcnt(0)                    // 00000000B7D8: BF8C0000
	v_and_b32_e32 v2, 0xfff, v0                                // 00000000B7DC: 260400FF 00000FFF
	v_mov_b32_e32 v3, 0                                        // 00000000B7E4: 7E060280
	v_cmp_ne_u64_e32 vcc, 0, v[2:3]                            // 00000000B7E8: 7DDA0480
	s_and_saveexec_b64 s[0:1], vcc                             // 00000000B7EC: BE80206A
	s_xor_b64 s[4:5], exec, s[0:1]                             // 00000000B7F0: 8884007E
	s_cbranch_execz 162                                        // 00000000B7F4: BF8800A2 <__ockl_dm_dealloc+0x2a8>
	v_and_b32_e32 v4, 0xffe00000, v0                           // 00000000B7F8: 260800FF FFE00000
	v_mov_b32_e32 v5, v1                                       // 00000000B800: 7E0A0301
	buffer_wbl2 sc1                                            // 00000000B804: E0A08000 00000000
	global_load_dwordx2 v[6:7], v[4:5], off                    // 00000000B80C: DC548000 067F0004
	s_load_dwordx2 s[0:1], s[8:9], 0x60                        // 00000000B814: C0060004 00000060
	s_movk_i32 s6, 0xff                                        // 00000000B81C: B00600FF
	s_movk_i32 s7, 0x1800                                      // 00000000B820: B0071800
	s_mov_b64 s[2:3], 0x2800                                   // 00000000B824: BE8201FF 00002800
	v_and_b32_e32 v17, 0x1fffff, v0                            // 00000000B82C: 262200FF 001FFFFF
	s_waitcnt lgkmcnt(0)                                       // 00000000B834: BF8CC07F
	v_mov_b64_e32 v[8:9], s[0:1]                               // 00000000B838: 7E107000
	v_mov_b32_e32 v18, 1                                       // 00000000B83C: 7E240281
	s_waitcnt vmcnt(0)                                         // 00000000B840: BF8C0F70
	v_lshrrev_b32_e32 v2, 1, v6                                // 00000000B844: 20040C81
	v_add_u32_e32 v2, 4, v2                                    // 00000000B848: 68040484
	v_lshlrev_b32_e64 v2, v2, 1                                // 00000000B84C: D1120002 00010302
	v_bfe_i32 v10, v6, 0, 1                                    // 00000000B854: D1C9000A 02050106
	v_lshrrev_b32_e32 v11, 1, v2                               // 00000000B85C: 20160481
	v_and_b32_e32 v10, v10, v11                                // 00000000B860: 2614170A
	v_add_u32_e32 v15, v10, v2                                 // 00000000B864: 681E050A
	v_cvt_f32_u32_e32 v2, v15                                  // 00000000B868: 7E040D0F
	v_cmp_lt_u32_e64 s[0:1], s6, v7                            // 00000000B86C: D0C90000 00020E06
	v_mad_u64_u32 v[8:9], s[6:7], v6, s7, v[8:9]               // 00000000B874: D1E80608 04200F06
	v_add_u32_e32 v1, 0xffffff00, v7                           // 00000000B87C: 68020EFF FFFFFF00
	v_lshl_add_u64 v[8:9], v[8:9], 0, s[2:3]                   // 00000000B884: D2080008 00090108
	v_lshrrev_b32_e32 v1, 8, v1                                // 00000000B88C: 20020288
	v_mad_u64_u32 v[10:11], s[2:3], v1, 24, v[8:9]             // 00000000B890: D1E8020A 04213101
	v_rcp_iflag_f32_e32 v1, v2                                 // 00000000B898: 7E024702
	v_sub_u32_e32 v0, 0, v15                                   // 00000000B89C: 6A001E80
	s_getpc_b64 s[2:3]                                         // 00000000B8A0: BE821C00
	s_add_u32 s2, s2, 0xffff555c                               // 00000000B8A4: 8002FF02 FFFF555C
	s_addc_u32 s3, s3, -1                                      // 00000000B8AC: 8203FF03 FFFFFFFF
	v_and_b32_e32 v16, 0xff, v7                                // 00000000B8B4: 26200EFF 000000FF
	v_mul_f32_e32 v1, 0x4f7ffffe, v1                           // 00000000B8BC: 0A0202FF 4F7FFFFE
	v_cvt_u32_f32_e32 v1, v1                                   // 00000000B8C4: 7E020F01
	v_mad_u64_u32 v[12:13], s[2:3], v6, 28, s[2:3]             // 00000000B8C8: D1E8020C 00093906
	v_mul_lo_u32 v0, v0, v1                                    // 00000000B8D0: D2850000 00020300
	v_mul_hi_u32 v0, v1, v0                                    // 00000000B8D8: D2860000 00020101
	v_add_u32_e32 v14, v1, v0                                  // 00000000B8E0: 681C0101
	v_mov_b32_e32 v2, 0                                        // 00000000B8E4: 7E040280
	v_cmp_ne_u32_e32 vcc, 0, v18                               // 00000000B8E8: 7D9A2480
	s_andn2_b64 s[6:7], s[6:7], exec                           // 00000000B8EC: 89867E06
	s_and_saveexec_b64 s[10:11], vcc                           // 00000000B8F0: BE8A206A
	s_cbranch_execz 92                                         // 00000000B8F4: BF88005C <__ockl_dm_dealloc+0x290>
	v_readfirstlane_b32 s2, v6                                 // 00000000B8F8: 7E040506
	v_readfirstlane_b32 s3, v7                                 // 00000000B8FC: 7E060507
	v_mov_b32_e32 v2, 1                                        // 00000000B900: 7E040281
	v_cmp_eq_u32_e32 vcc, s2, v6                               // 00000000B904: 7D940C02
	v_cmp_eq_u32_e64 s[2:3], s3, v7                            // 00000000B908: D0CA0002 00020E03
	s_and_b64 s[14:15], vcc, s[2:3]                            // 00000000B910: 868E026A
	s_mov_b64 s[2:3], -1                                       // 00000000B914: BE8201C1
	s_and_saveexec_b64 s[12:13], s[14:15]                      // 00000000B918: BE8C200E
	s_cbranch_execz 78                                         // 00000000B91C: BF88004E <__ockl_dm_dealloc+0x280>
	s_mov_b64 s[14:15], exec                                   // 00000000B920: BE8E017E
	v_mbcnt_lo_u32_b32 v0, exec_lo, 0                          // 00000000B924: D28C0000 0001007E
	v_mbcnt_hi_u32_b32 v0, s15, v0                             // 00000000B92C: D28D0000 0002000F
	v_mov_b32_e32 v1, 0                                        // 00000000B934: 7E020280
	v_cmp_eq_u32_e32 vcc, 0, v0                                // 00000000B938: 7D940080
	v_mov_b32_e32 v0, 0                                        // 00000000B93C: 7E000280
	s_and_saveexec_b64 s[2:3], vcc                             // 00000000B940: BE82206A
	s_cbranch_execz 11                                         // 00000000B944: BF88000B <__ockl_dm_dealloc+0x19c>
	v_mov_b32_e32 v2, v7                                       // 00000000B948: 7E040307
	v_mov_b64_e32 v[0:1], v[8:9]                               // 00000000B94C: 7E007108
	s_and_saveexec_b64 s[16:17], s[0:1]                        // 00000000B950: BE902000
	s_cbranch_execz 3                                          // 00000000B954: BF880003 <__ockl_dm_dealloc+0x18c>
	global_load_dwordx2 v[0:1], v[10:11], off sc1              // 00000000B958: DE548000 007F000A
	v_mov_b32_e32 v2, v16                                      // 00000000B960: 7E040310
	s_or_b64 exec, exec, s[16:17]                              // 00000000B964: 87FE107E
	s_waitcnt vmcnt(0)                                         // 00000000B968: BF8C0F70
	v_mad_u64_u32 v[0:1], s[16:17], v2, 24, v[0:1]             // 00000000B96C: D1E81000 04013102
	s_or_b64 exec, exec, s[2:3]                                // 00000000B974: 87FE027E
	global_load_dword v2, v[12:13], off offset:12              // 00000000B978: DC50800C 027F000C
	v_readfirstlane_b32 s16, v0                                // 00000000B980: 7E200500
	v_readfirstlane_b32 s17, v1                                // 00000000B984: 7E220501
	s_waitcnt vmcnt(0)                                         // 00000000B988: BF8C0F70
	v_sub_u32_e32 v2, v17, v2                                  // 00000000B98C: 6A040511
	v_mul_hi_u32 v18, v2, v14                                  // 00000000B990: D2860012 00021D02
	v_mul_lo_u32 v19, v18, v15                                 // 00000000B998: D2850013 00021F12
	v_sub_u32_e32 v2, v2, v19                                  // 00000000B9A0: 6A042702
	v_add_u32_e32 v20, 1, v18                                  // 00000000B9A4: 68282481
	v_cmp_ge_u32_e64 s[2:3], v2, v15                           // 00000000B9A8: D0CE0002 00021F02
	v_sub_u32_e32 v19, v2, v15                                 // 00000000B9B0: 6A261F02
	s_nop 0                                                    // 00000000B9B4: BF800000
	v_cndmask_b32_e64 v18, v18, v20, s[2:3]                    // 00000000B9B8: D1000012 000A2912
	v_cndmask_b32_e64 v2, v2, v19, s[2:3]                      // 00000000B9C0: D1000002 000A2702
	v_add_u32_e32 v19, 1, v18                                  // 00000000B9C8: 68262481
	v_cmp_ge_u32_e64 s[2:3], v2, v15                           // 00000000B9CC: D0CE0002 00021F02
	s_nop 1                                                    // 00000000B9D4: BF800001
	v_cndmask_b32_e64 v2, v18, v19, s[2:3]                     // 00000000B9D8: D1000002 000A2712
	v_lshlrev_b32_e64 v18, v2, 1                               // 00000000B9E0: D1120012 00010302
	v_lshrrev_b32_e32 v2, 3, v2                                // 00000000B9E8: 20040483
	v_and_b32_e32 v2, 0x1ffffffc, v2                           // 00000000B9EC: 260404FF 1FFFFFFC
	v_not_b32_e32 v20, v18                                     // 00000000B9F4: 7E285712
	v_lshl_add_u64 v[18:19], v[4:5], 0, v[2:3]                 // 00000000B9F8: D2080012 04090104
	global_atomic_and v[18:19], v20, off offset:16             // 00000000BA00: DD208010 007F1412
	s_and_saveexec_b64 s[2:3], vcc                             // 00000000BA08: BE82206A
	s_cbranch_execz 15                                         // 00000000BA0C: BF88000F <__ockl_dm_dealloc+0x274>
	s_mov_b64 s[18:19], exec                                   // 00000000BA10: BE92017E
	v_mbcnt_lo_u32_b32 v0, s18, 0                              // 00000000BA14: D28C0000 00010012
	v_mbcnt_hi_u32_b32 v0, s19, v0                             // 00000000BA1C: D28D0000 00020013
	v_cmp_eq_u32_e32 vcc, 0, v0                                // 00000000BA24: 7D940080
	s_and_b64 s[20:21], exec, vcc                              // 00000000BA28: 86946A7E
	s_mov_b64 exec, s[20:21]                                   // 00000000BA2C: BEFE0114
	s_cbranch_execz 6                                          // 00000000BA30: BF880006 <__ockl_dm_dealloc+0x274>
	s_bcnt1_i32_b64 s14, s[14:15]                              // 00000000BA34: BE8E0D0E
	s_bcnt1_i32_b64 s15, s[18:19]                              // 00000000BA38: BE8F0D12
	s_mul_i32 s14, s14, s15                                    // 00000000BA3C: 920E0F0E
	v_mov_b32_e32 v0, s14                                      // 00000000BA40: 7E00020E
	global_atomic_sub v3, v0, s[16:17] offset:16               // 00000000BA44: DD0C8010 00100003
	s_or_b64 exec, exec, s[2:3]                                // 00000000BA4C: 87FE027E
	v_mov_b32_e32 v2, 0                                        // 00000000BA50: 7E040280
	s_xor_b64 s[2:3], exec, -1                                 // 00000000BA54: 8882C17E
	s_or_b64 exec, exec, s[12:13]                              // 00000000BA58: 87FE0C7E
	s_andn2_b64 s[6:7], s[6:7], exec                           // 00000000BA5C: 89867E06
	s_and_b64 s[2:3], s[2:3], exec                             // 00000000BA60: 86827E02
	s_or_b64 s[6:7], s[6:7], s[2:3]                            // 00000000BA64: 87860206
	s_or_b64 exec, exec, s[10:11]                              // 00000000BA68: 87FE0A7E
	v_cndmask_b32_e64 v18, 0, 1, s[6:7]                        // 00000000BA6C: D1000012 00190280
	v_cmp_ne_u32_e32 vcc, 0, v18                               // 00000000BA74: 7D9A2480
	v_mov_b32_e32 v18, v2                                      // 00000000BA78: 7E240302
	s_cbranch_vccnz 65433                                      // 00000000BA7C: BF87FF99 <__ockl_dm_dealloc+0x10c>
	s_andn2_saveexec_b64 s[2:3], s[4:5]                        // 00000000BA80: BE822304
	s_cbranch_execz 330                                        // 00000000BA84: BF88014A <__ockl_dm_dealloc+0x7d8>
	v_cmp_ne_u64_e32 vcc, 0, v[0:1]                            // 00000000BA88: 7DDA0080
	s_and_saveexec_b64 s[4:5], vcc                             // 00000000BA8C: BE84206A
	s_cbranch_execz 326                                        // 00000000BA90: BF880146 <__ockl_dm_dealloc+0x7d4>
	s_load_dwordx2 s[6:7], s[8:9], 0x50                        // 00000000BA94: C0060184 00000050
	v_mbcnt_lo_u32_b32 v2, -1, 0                               // 00000000BA9C: D28C0002 000100C1
	v_mbcnt_hi_u32_b32 v3, -1, v2                              // 00000000BAA4: D28D0003 000204C1
	v_mov_b64_e32 v[8:9], 0                                    // 00000000BAAC: 7E107080
	v_readfirstlane_b32 s0, v3                                 // 00000000BAB0: 7E000503
	s_nop 1                                                    // 00000000BAB4: BF800001
	v_cmp_eq_u32_e64 s[0:1], s0, v3                            // 00000000BAB8: D0CA0000 00020600
	s_and_saveexec_b64 s[10:11], s[0:1]                        // 00000000BAC0: BE8A2000
	s_cbranch_execz 66                                         // 00000000BAC4: BF880042 <__ockl_dm_dealloc+0x3f8>
	v_mov_b32_e32 v2, 0                                        // 00000000BAC8: 7E040280
	s_waitcnt lgkmcnt(0)                                       // 00000000BACC: BF8CC07F
	global_load_dwordx2 v[6:7], v2, s[6:7] offset:24 sc0 sc1   // 00000000BAD0: DE558018 06060002
	s_waitcnt vmcnt(0)                                         // 00000000BAD8: BF8C0F70
	buffer_inv sc0 sc1                                         // 00000000BADC: E0A4C000 00000000
	global_load_dwordx2 v[4:5], v2, s[6:7] offset:40           // 00000000BAE4: DC548028 04060002
	global_load_dwordx2 v[8:9], v2, s[6:7]                     // 00000000BAEC: DC548000 08060002
	s_waitcnt vmcnt(1)                                         // 00000000BAF4: BF8C0F71
	v_and_b32_e32 v4, v4, v6                                   // 00000000BAF8: 26080D04
	v_and_b32_e32 v5, v5, v7                                   // 00000000BAFC: 260A0F05
	v_mul_lo_u32 v5, v5, 24                                    // 00000000BB00: D2850005 00013105
	v_mul_hi_u32 v10, v4, 24                                   // 00000000BB08: D286000A 00013104
	v_add_u32_e32 v5, v10, v5                                  // 00000000BB10: 680A0B0A
	v_mul_lo_u32 v4, v4, 24                                    // 00000000BB14: D2850004 00013104
	s_waitcnt vmcnt(0)                                         // 00000000BB1C: BF8C0F70
	v_lshl_add_u64 v[4:5], v[8:9], 0, v[4:5]                   // 00000000BB20: D2080004 04110108
	global_load_dwordx2 v[4:5], v[4:5], off sc0 sc1            // 00000000BB28: DE558000 047F0004
	s_waitcnt vmcnt(0)                                         // 00000000BB30: BF8C0F70
	global_atomic_cmpswap_x2 v[8:9], v2, v[4:7], s[6:7] offset:24 sc0 sc1// 00000000BB34: DF858018 08060402
	s_waitcnt vmcnt(0)                                         // 00000000BB3C: BF8C0F70
	buffer_inv sc0 sc1                                         // 00000000BB40: E0A4C000 00000000
	v_cmp_ne_u64_e32 vcc, v[8:9], v[6:7]                       // 00000000BB48: 7DDA0D08
	s_and_saveexec_b64 s[12:13], vcc                           // 00000000BB4C: BE8C206A
	s_cbranch_execz 30                                         // 00000000BB50: BF88001E <__ockl_dm_dealloc+0x3f4>
	s_mov_b64 s[14:15], 0                                      // 00000000BB54: BE8E0180
	s_sleep 1                                                  // 00000000BB58: BF8E0001
	global_load_dwordx2 v[4:5], v2, s[6:7] offset:40           // 00000000BB5C: DC548028 04060002
	global_load_dwordx2 v[10:11], v2, s[6:7]                   // 00000000BB64: DC548000 0A060002
	v_mov_b64_e32 v[6:7], v[8:9]                               // 00000000BB6C: 7E0C7108
	s_waitcnt vmcnt(1)                                         // 00000000BB70: BF8C0F71
	v_and_b32_e32 v4, v4, v6                                   // 00000000BB74: 26080D04
	v_and_b32_e32 v9, v5, v7                                   // 00000000BB78: 26120F05
	s_waitcnt vmcnt(0)                                         // 00000000BB7C: BF8C0F70
	v_mad_u64_u32 v[4:5], s[16:17], v4, 24, v[10:11]           // 00000000BB80: D1E81004 04293104
	v_mov_b32_e32 v8, v5                                       // 00000000BB88: 7E100305
	v_mad_u64_u32 v[8:9], s[16:17], v9, 24, v[8:9]             // 00000000BB8C: D1E81008 04213109
	v_mov_b32_e32 v5, v8                                       // 00000000BB94: 7E0A0308
	global_load_dwordx2 v[4:5], v[4:5], off sc0 sc1            // 00000000BB98: DE558000 047F0004
	s_waitcnt vmcnt(0)                                         // 00000000BBA0: BF8C0F70
	global_atomic_cmpswap_x2 v[8:9], v2, v[4:7], s[6:7] offset:24 sc0 sc1// 00000000BBA4: DF858018 08060402
	s_waitcnt vmcnt(0)                                         // 00000000BBAC: BF8C0F70
	buffer_inv sc0 sc1                                         // 00000000BBB0: E0A4C000 00000000
	v_cmp_eq_u64_e32 vcc, v[8:9], v[6:7]                       // 00000000BBB8: 7DD40D08
	s_or_b64 s[14:15], vcc, s[14:15]                           // 00000000BBBC: 878E0E6A
	s_andn2_b64 exec, exec, s[14:15]                           // 00000000BBC0: 89FE0E7E
	s_cbranch_execnz 65508                                     // 00000000BBC4: BF89FFE4 <__ockl_dm_dealloc+0x380>
	s_or_b64 exec, exec, s[14:15]                              // 00000000BBC8: 87FE0E7E
	s_or_b64 exec, exec, s[12:13]                              // 00000000BBCC: 87FE0C7E
	s_or_b64 exec, exec, s[10:11]                              // 00000000BBD0: 87FE0A7E
	v_mov_b32_e32 v2, 0                                        // 00000000BBD4: 7E040280
	s_waitcnt lgkmcnt(0)                                       // 00000000BBD8: BF8CC07F
	global_load_dwordx2 v[10:11], v2, s[6:7] offset:40         // 00000000BBDC: DC548028 0A060002
	global_load_dwordx4 v[4:7], v2, s[6:7]                     // 00000000BBE4: DC5C8000 04060002
	v_readfirstlane_b32 s11, v9                                // 00000000BBEC: 7E160509
	v_readfirstlane_b32 s10, v8                                // 00000000BBF0: 7E140508
	s_mov_b64 s[12:13], exec                                   // 00000000BBF4: BE8C017E
	s_waitcnt vmcnt(1)                                         // 00000000BBF8: BF8C0F71
	v_readfirstlane_b32 s14, v10                               // 00000000BBFC: 7E1C050A
	v_readfirstlane_b32 s15, v11                               // 00000000BC00: 7E1E050B
	s_and_b64 s[14:15], s[14:15], s[10:11]                     // 00000000BC04: 868E0A0E
	s_mul_i32 s16, s15, 24                                     // 00000000BC08: 9210980F
	s_mul_hi_u32 s17, s14, 24                                  // 00000000BC0C: 9611980E
	s_add_i32 s17, s17, s16                                    // 00000000BC10: 81111011
	s_mul_i32 s16, s14, 24                                     // 00000000BC14: 9210980E
	s_waitcnt vmcnt(0)                                         // 00000000BC18: BF8C0F70
	v_lshl_add_u64 v[8:9], v[4:5], 0, s[16:17]                 // 00000000BC1C: D2080008 00410104
	s_and_saveexec_b64 s[16:17], s[0:1]                        // 00000000BC24: BE902000
	s_cbranch_execz 5                                          // 00000000BC28: BF880005 <__ockl_dm_dealloc+0x468>
	v_mov_b64_e32 v[10:11], s[12:13]                           // 00000000BC2C: 7E14700C
	v_mov_b32_e32 v12, 3                                       // 00000000BC30: 7E180283
	v_mov_b32_e32 v13, 1                                       // 00000000BC34: 7E1A0281
	global_store_dwordx4 v[8:9], v[10:13], off offset:8        // 00000000BC38: DC7C8008 007F0A08
	s_or_b64 exec, exec, s[16:17]                              // 00000000BC40: 87FE107E
	s_lshl_b64 s[12:13], s[14:15], 12                          // 00000000BC44: 8E8C8C0E
	v_lshl_add_u64 v[6:7], v[6:7], 0, s[12:13]                 // 00000000BC48: D2080006 00310106
	s_mov_b32 s12, 0                                           // 00000000BC50: BE8C0080
	v_lshlrev_b32_e32 v10, 6, v3                               // 00000000BC54: 24140686
	v_mov_b32_e32 v3, v2                                       // 00000000BC58: 7E060302
	v_readfirstlane_b32 s16, v6                                // 00000000BC5C: 7E200506
	v_readfirstlane_b32 s17, v7                                // 00000000BC60: 7E220507
	s_mov_b32 s13, s12                                         // 00000000BC64: BE8D000C
	s_mov_b32 s14, s12                                         // 00000000BC68: BE8E000C
	s_mov_b32 s15, s12                                         // 00000000BC6C: BE8F000C
	s_nop 1                                                    // 00000000BC70: BF800001
	global_store_dwordx4 v10, v[0:3], s[16:17]                 // 00000000BC74: DC7C8000 0010000A
	s_nop 1                                                    // 00000000BC7C: BF800001
	v_mov_b64_e32 v[0:1], s[12:13]                             // 00000000BC80: 7E00700C
	v_mov_b64_e32 v[2:3], s[14:15]                             // 00000000BC84: 7E04700E
	global_store_dwordx4 v10, v[0:3], s[16:17] offset:16       // 00000000BC88: DC7C8010 0010000A
	global_store_dwordx4 v10, v[0:3], s[16:17] offset:32       // 00000000BC90: DC7C8020 0010000A
	global_store_dwordx4 v10, v[0:3], s[16:17] offset:48       // 00000000BC98: DC7C8030 0010000A
	s_and_saveexec_b64 s[12:13], s[0:1]                        // 00000000BCA0: BE8C2000
	s_cbranch_execz 85                                         // 00000000BCA4: BF880055 <__ockl_dm_dealloc+0x624>
	v_mov_b32_e32 v6, 0                                        // 00000000BCA8: 7E0C0280
	global_load_dwordx2 v[12:13], v6, s[6:7] offset:32 sc0 sc1 // 00000000BCAC: DE558020 0C060006
	global_load_dwordx2 v[0:1], v6, s[6:7] offset:40           // 00000000BCB4: DC548028 00060006
	v_mov_b32_e32 v10, s10                                     // 00000000BCBC: 7E14020A
	v_mov_b32_e32 v11, s11                                     // 00000000BCC0: 7E16020B
	s_waitcnt vmcnt(0)                                         // 00000000BCC4: BF8C0F70
	v_and_b32_e32 v0, s10, v0                                  // 00000000BCC8: 2600000A
	v_and_b32_e32 v1, s11, v1                                  // 00000000BCCC: 2602020B
	v_mul_lo_u32 v1, v1, 24                                    // 00000000BCD0: D2850001 00013101
	v_mul_hi_u32 v2, v0, 24                                    // 00000000BCD8: D2860002 00013100
	v_mul_lo_u32 v0, v0, 24                                    // 00000000BCE0: D2850000 00013100
	v_add_u32_e32 v1, v2, v1                                   // 00000000BCE8: 68020302
	v_lshl_add_u64 v[4:5], v[4:5], 0, v[0:1]                   // 00000000BCEC: D2080004 04010104
	global_store_dwordx2 v[4:5], v[12:13], off                 // 00000000BCF4: DC748000 007F0C04
	buffer_wbl2 sc0 sc1                                        // 00000000BCFC: E0A0C000 00000000
	s_waitcnt vmcnt(0)                                         // 00000000BD04: BF8C0F70
	global_atomic_cmpswap_x2 v[2:3], v6, v[10:13], s[6:7] offset:32 sc0 sc1// 00000000BD08: DF858020 02060A06
	s_waitcnt vmcnt(0)                                         // 00000000BD10: BF8C0F70
	v_cmp_ne_u64_e32 vcc, v[2:3], v[12:13]                     // 00000000BD14: 7DDA1902
	s_and_saveexec_b64 s[14:15], vcc                           // 00000000BD18: BE8E206A
	s_cbranch_execz 17                                         // 00000000BD1C: BF880011 <__ockl_dm_dealloc+0x58c>
	s_mov_b64 s[16:17], 0                                      // 00000000BD20: BE900180
	s_sleep 1                                                  // 00000000BD24: BF8E0001
	global_store_dwordx2 v[4:5], v[2:3], off                   // 00000000BD28: DC748000 007F0204
	v_mov_b32_e32 v0, s10                                      // 00000000BD30: 7E00020A
	v_mov_b32_e32 v1, s11                                      // 00000000BD34: 7E02020B
	buffer_wbl2 sc0 sc1                                        // 00000000BD38: E0A0C000 00000000
	s_waitcnt vmcnt(0)                                         // 00000000BD40: BF8C0F70
	global_atomic_cmpswap_x2 v[0:1], v6, v[0:3], s[6:7] offset:32 sc0 sc1// 00000000BD44: DF858020 00060006
	s_waitcnt vmcnt(0)                                         // 00000000BD4C: BF8C0F70
	v_cmp_eq_u64_e32 vcc, v[0:1], v[2:3]                       // 00000000BD50: 7DD40500
	s_or_b64 s[16:17], vcc, s[16:17]                           // 00000000BD54: 8790106A
	v_mov_b64_e32 v[2:3], v[0:1]                               // 00000000BD58: 7E047100
	s_andn2_b64 exec, exec, s[16:17]                           // 00000000BD5C: 89FE107E
	s_cbranch_execnz 65520                                     // 00000000BD60: BF89FFF0 <__ockl_dm_dealloc+0x54c>
	s_or_b64 exec, exec, s[14:15]                              // 00000000BD64: 87FE0E7E
	v_mov_b32_e32 v3, 0                                        // 00000000BD68: 7E060280
	global_load_dwordx2 v[0:1], v3, s[6:7] offset:16           // 00000000BD6C: DC548010 00060003
	s_mov_b64 s[14:15], exec                                   // 00000000BD74: BE8E017E
	v_mbcnt_lo_u32_b32 v2, s14, 0                              // 00000000BD78: D28C0002 0001000E
	v_mbcnt_hi_u32_b32 v2, s15, v2                             // 00000000BD80: D28D0002 0002040F
	v_cmp_eq_u32_e32 vcc, 0, v2                                // 00000000BD88: 7D940480
	s_and_saveexec_b64 s[16:17], vcc                           // 00000000BD8C: BE90206A
	s_cbranch_execz 7                                          // 00000000BD90: BF880007 <__ockl_dm_dealloc+0x5d8>
	s_bcnt1_i32_b64 s14, s[14:15]                              // 00000000BD94: BE8E0D0E
	v_mov_b32_e32 v2, s14                                      // 00000000BD98: 7E04020E
	buffer_wbl2 sc0 sc1                                        // 00000000BD9C: E0A0C000 00000000
	s_waitcnt vmcnt(0)                                         // 00000000BDA4: BF8C0F70
	global_atomic_add_x2 v[0:1], v[2:3], off offset:8 sc1      // 00000000BDA8: DF888008 007F0200
	s_or_b64 exec, exec, s[16:17]                              // 00000000BDB0: 87FE107E
	s_waitcnt vmcnt(0)                                         // 00000000BDB4: BF8C0F70
	global_load_dwordx2 v[2:3], v[0:1], off offset:16          // 00000000BDB8: DC548010 027F0000
	s_waitcnt vmcnt(0)                                         // 00000000BDC0: BF8C0F70
	v_cmp_eq_u64_e32 vcc, 0, v[2:3]                            // 00000000BDC4: 7DD40480
	s_cbranch_vccnz 12                                         // 00000000BDC8: BF87000C <__ockl_dm_dealloc+0x624>
	global_load_dword v0, v[0:1], off offset:24                // 00000000BDCC: DC508018 007F0000
	v_mov_b32_e32 v1, 0                                        // 00000000BDD4: 7E020280
	s_waitcnt vmcnt(0)                                         // 00000000BDD8: BF8C0F70
	v_readfirstlane_b32 s14, v0                                // 00000000BDDC: 7E1C0500
	s_and_b32 m0, s14, 0xffffff                                // 00000000BDE0: 867CFF0E 00FFFFFF
	buffer_wbl2 sc0 sc1                                        // 00000000BDE8: E0A0C000 00000000
	global_store_dwordx2 v[2:3], v[0:1], off sc0 sc1           // 00000000BDF0: DE758000 007F0002
	s_sendmsg sendmsg(MSG_INTERRUPT)                           // 00000000BDF8: BF900001
	s_or_b64 exec, exec, s[12:13]                              // 00000000BDFC: 87FE0C7E
	v_mov_b32_e32 v0, 1                                        // 00000000BE00: 7E000281
	s_and_saveexec_b64 s[12:13], s[0:1]                        // 00000000BE04: BE8C2000
	s_cbranch_execz 6                                          // 00000000BE08: BF880006 <__ockl_dm_dealloc+0x64c>
	global_load_dword v0, v[8:9], off offset:20 sc0 sc1        // 00000000BE0C: DE518014 007F0008
	s_waitcnt vmcnt(0)                                         // 00000000BE14: BF8C0F70
	buffer_inv sc0 sc1                                         // 00000000BE18: E0A4C000 00000000
	v_and_b32_e32 v0, 1, v0                                    // 00000000BE20: 26000081
	s_or_b64 exec, exec, s[12:13]                              // 00000000BE24: 87FE0C7E
	v_readfirstlane_b32 s12, v0                                // 00000000BE28: 7E180500
	s_cmp_eq_u32 s12, 0                                        // 00000000BE2C: BF06800C
	s_cbranch_scc1 3                                           // 00000000BE30: BF850003 <__ockl_dm_dealloc+0x668>
	s_mov_b64 s[12:13], 0                                      // 00000000BE34: BE8C0180
	s_sleep 1                                                  // 00000000BE38: BF8E0001
	s_branch 1                                                 // 00000000BE3C: BF820001 <__ockl_dm_dealloc+0x66c>
	s_mov_b64 s[12:13], -1                                     // 00000000BE40: BE8C01C1
	s_andn2_b64 vcc, exec, s[12:13]                            // 00000000BE44: 89EA0C7E
	s_cbranch_vccnz 65517                                      // 00000000BE48: BF87FFED <__ockl_dm_dealloc+0x628>
	s_and_saveexec_b64 s[12:13], s[0:1]                        // 00000000BE4C: BE8C2000
	s_cbranch_execz 55                                         // 00000000BE50: BF880037 <__ockl_dm_dealloc+0x758>
	v_mov_b32_e32 v6, 0                                        // 00000000BE54: 7E0C0280
	global_load_dwordx2 v[0:1], v6, s[6:7] offset:40           // 00000000BE58: DC548028 00060006
	global_load_dwordx2 v[10:11], v6, s[6:7] offset:24 sc0 sc1 // 00000000BE60: DE558018 0A060006
	global_load_dwordx2 v[2:3], v6, s[6:7]                     // 00000000BE68: DC548000 02060006
	s_waitcnt vmcnt(2)                                         // 00000000BE70: BF8C0F72
	v_readfirstlane_b32 s14, v0                                // 00000000BE74: 7E1C0500
	v_readfirstlane_b32 s15, v1                                // 00000000BE78: 7E1E0501
	s_add_u32 s16, s14, 1                                      // 00000000BE7C: 8010810E
	s_addc_u32 s17, s15, 0                                     // 00000000BE80: 8211800F
	s_add_u32 s0, s16, s10                                     // 00000000BE84: 80000A10
	s_addc_u32 s1, s17, s11                                    // 00000000BE88: 82010B11
	s_cmp_eq_u64 s[0:1], 0                                     // 00000000BE8C: BF128000
	s_cselect_b32 s1, s17, s1                                  // 00000000BE90: 85010111
	s_cselect_b32 s0, s16, s0                                  // 00000000BE94: 85000010
	s_and_b64 s[10:11], s[0:1], s[14:15]                       // 00000000BE98: 868A0E00
	s_mul_i32 s11, s11, 24                                     // 00000000BE9C: 920B980B
	s_mul_hi_u32 s14, s10, 24                                  // 00000000BEA0: 960E980A
	s_mul_i32 s10, s10, 24                                     // 00000000BEA4: 920A980A
	s_add_i32 s11, s14, s11                                    // 00000000BEA8: 810B0B0E
	s_waitcnt vmcnt(0)                                         // 00000000BEAC: BF8C0F70
	v_lshl_add_u64 v[4:5], v[2:3], 0, s[10:11]                 // 00000000BEB0: D2080004 00290102
	v_mov_b32_e32 v8, s0                                       // 00000000BEB8: 7E100200
	global_store_dwordx2 v[4:5], v[10:11], off                 // 00000000BEBC: DC748000 007F0A04
	v_mov_b32_e32 v9, s1                                       // 00000000BEC4: 7E120201
	buffer_wbl2 sc0 sc1                                        // 00000000BEC8: E0A0C000 00000000
	s_waitcnt vmcnt(0)                                         // 00000000BED0: BF8C0F70
	global_atomic_cmpswap_x2 v[2:3], v6, v[8:11], s[6:7] offset:24 sc0 sc1// 00000000BED4: DF858018 02060806
	s_mov_b64 s[10:11], 0                                      // 00000000BEDC: BE8A0180
	s_waitcnt vmcnt(0)                                         // 00000000BEE0: BF8C0F70
	v_cmp_ne_u64_e32 vcc, v[2:3], v[10:11]                     // 00000000BEE4: 7DDA1502
	s_and_b64 exec, exec, vcc                                  // 00000000BEE8: 86FE6A7E
	s_cbranch_execz 16                                         // 00000000BEEC: BF880010 <__ockl_dm_dealloc+0x758>
	s_sleep 1                                                  // 00000000BEF0: BF8E0001
	global_store_dwordx2 v[4:5], v[2:3], off                   // 00000000BEF4: DC748000 007F0204
	v_mov_b32_e32 v0, s0                                       // 00000000BEFC: 7E000200
	v_mov_b32_e32 v1, s1                                       // 00000000BF00: 7E020201
	buffer_wbl2 sc0 sc1                                        // 00000000BF04: E0A0C000 00000000
	s_waitcnt vmcnt(0)                                         // 00000000BF0C: BF8C0F70
	global_atomic_cmpswap_x2 v[0:1], v6, v[0:3], s[6:7] offset:24 sc0 sc1// 00000000BF10: DF858018 00060006
	s_waitcnt vmcnt(0)                                         // 00000000BF18: BF8C0F70
	v_cmp_eq_u64_e32 vcc, v[0:1], v[2:3]                       // 00000000BF1C: 7DD40500
	s_or_b64 s[10:11], vcc, s[10:11]                           // 00000000BF20: 878A0A6A
	v_mov_b64_e32 v[2:3], v[0:1]                               // 00000000BF24: 7E047100
	s_andn2_b64 exec, exec, s[10:11]                           // 00000000BF28: 89FE0A7E
	s_cbranch_execnz 65520                                     // 00000000BF2C: BF89FFF0 <__ockl_dm_dealloc+0x718>
	s_or_b64 exec, exec, s[12:13]                              // 00000000BF30: 87FE0C7E
	s_mov_b64 s[0:1], exec                                     // 00000000BF34: BE80017E
	v_mbcnt_lo_u32_b32 v0, exec_lo, 0                          // 00000000BF38: D28C0000 0001007E
	v_mbcnt_hi_u32_b32 v0, s1, v0                              // 00000000BF40: D28D0000 00020001
	v_cmp_eq_u32_e32 vcc, 0, v0                                // 00000000BF48: 7D940080
	s_and_b64 s[6:7], exec, vcc                                // 00000000BF4C: 86866A7E
	s_mov_b64 exec, s[6:7]                                     // 00000000BF50: BEFE0106
	s_cbranch_execz 21                                         // 00000000BF54: BF880015 <__ockl_dm_dealloc+0x7d4>
	s_mov_b64 s[6:7], exec                                     // 00000000BF58: BE86017E
	v_mbcnt_lo_u32_b32 v0, s6, 0                               // 00000000BF5C: D28C0000 00010006
	v_mbcnt_hi_u32_b32 v0, s7, v0                              // 00000000BF64: D28D0000 00020007
	v_cmp_eq_u32_e32 vcc, 0, v0                                // 00000000BF6C: 7D940080
	s_and_b64 s[10:11], exec, vcc                              // 00000000BF70: 868A6A7E
	s_mov_b64 exec, s[10:11]                                   // 00000000BF74: BEFE010A
	s_cbranch_execz 12                                         // 00000000BF78: BF88000C <__ockl_dm_dealloc+0x7d4>
	s_bcnt1_i32_b64 s10, s[0:1]                                // 00000000BF7C: BE8A0D00
	s_load_dwordx2 s[0:1], s[8:9], 0x60                        // 00000000BF80: C0060004 00000060
	s_bcnt1_i32_b64 s6, s[6:7]                                 // 00000000BF88: BE860D06
	s_mul_i32 s10, s10, s6                                     // 00000000BF8C: 920A060A
	v_mov_b32_e32 v0, s10                                      // 00000000BF90: 7E00020A
	v_mov_b32_e32 v1, 0                                        // 00000000BF94: 7E020280
	v_mov_b32_e32 v2, 0x1a000                                  // 00000000BF98: 7E0402FF 0001A000
	s_waitcnt lgkmcnt(0)                                       // 00000000BFA0: BF8CC07F
	global_atomic_sub_x2 v2, v[0:1], s[0:1] offset:2184        // 00000000BFA4: DD8C8888 00000002
	s_or_b64 exec, exec, s[4:5]                                // 00000000BFAC: 87FE047E
	s_or_b64 exec, exec, s[2:3]                                // 00000000BFB0: 87FE027E
	s_waitcnt vmcnt(0) lgkmcnt(0)                              // 00000000BFB4: BF8C0070
	s_setpc_b64 s[30:31]                                       // 00000000BFB8: BE801D1E
	s_nop 0                                                    // 00000000BFBC: BF800000
	s_nop 0                                                    // 00000000BFC0: BF800000
	s_nop 0                                                    // 00000000BFC4: BF800000
	s_nop 0                                                    // 00000000BFC8: BF800000
	s_nop 0                                                    // 00000000BFCC: BF800000
	s_nop 0                                                    // 00000000BFD0: BF800000
	s_nop 0                                                    // 00000000BFD4: BF800000
	s_nop 0                                                    // 00000000BFD8: BF800000
	s_nop 0                                                    // 00000000BFDC: BF800000
	s_nop 0                                                    // 00000000BFE0: BF800000
	s_nop 0                                                    // 00000000BFE4: BF800000
	s_nop 0                                                    // 00000000BFE8: BF800000
	s_nop 0                                                    // 00000000BFEC: BF800000
	s_nop 0                                                    // 00000000BFF0: BF800000
	s_nop 0                                                    // 00000000BFF4: BF800000
	s_nop 0                                                    // 00000000BFF8: BF800000
	s_nop 0                                                    // 00000000BFFC: BF800000

000000000000c000 <allocate>:
	s_mov_b64 s[80:81], s[0:1]                                 // 00000000C000: BED00100
	s_load_dword s0, s[0:1], 0x1c                              // 00000000C004: C0020000 0000001C
	s_nop 0                                                    // 00000000C00C: BF800000
	s_load_dwordx2 s[82:83], s[80:81], 0x8                     // 00000000C010: C00614A8 00000008
	v_mov_b32_e32 v41, v0                                      // 00000000C018: 7E520300
	s_mov_b32 s32, 0                                           // 00000000C01C: BEA00080
	s_waitcnt lgkmcnt(0)                                       // 00000000C020: BF8CC07F
	s_and_b32 s0, s0, 0xffff                                   // 00000000C024: 8600FF00 0000FFFF
	s_ashr_i32 s84, s82, 31                                    // 00000000C02C: 90549F52
	s_add_u32 s8, s80, 16                                      // 00000000C030: 80089050
	s_addc_u32 s9, s81, 0                                      // 00000000C034: 82098051
	s_getpc_b64 s[86:87]                                       // 00000000C038: BED61C00
	s_add_u32 s86, s86, 0xffffa8c4                             // 00000000C03C: 8056FF56 FFFFA8C4
	s_addc_u32 s87, s87, -1                                    // 00000000C044: 8257FF57 FFFFFFFF
	v_mov_b32_e32 v0, s82                                      // 00000000C04C: 7E000252
	v_mov_b32_e32 v1, s84                                      // 00000000C050: 7E020254
	s_mul_i32 s71, s2, s0                                      // 00000000C054: 92470002
	s_swappc_b64 s[30:31], s[86:87]                            // 00000000C058: BE9E1E56
	s_ashr_i32 s33, s83, 31                                    // 00000000C05C: 90219F53
	v_mov_b32_e32 v42, v0                                      // 00000000C060: 7E540300
	v_mov_b32_e32 v43, v1                                      // 00000000C064: 7E560301
	v_mov_b32_e32 v0, s83                                      // 00000000C068: 7E000253
	v_mov_b32_e32 v1, s33                                      // 00000000C06C: 7E020221
	s_swappc_b64 s[30:31], s[86:87]                            // 00000000C070: BE9E1E56
	v_mov_b32_e32 v22, v0                                      // 00000000C074: 7E2C0300
	v_mov_b32_e32 v23, v1                                      // 00000000C078: 7E2E0301
	v_cmp_eq_u64_e32 vcc, 0, v[42:43]                          // 00000000C07C: 7DD45480
	v_cmp_eq_u64_e64 s[0:1], 0, v[22:23]                       // 00000000C080: D0EA0000 00022C80
	s_or_b64 s[0:1], vcc, s[0:1]                               // 00000000C088: 8780006A
	v_mov_b64_e32 v[0:1], v[22:23]                             // 00000000C08C: 7E007116
	s_and_saveexec_b64 s[2:3], s[0:1]                          // 00000000C090: BE822000
	s_xor_b64 s[0:1], exec, s[2:3]                             // 00000000C094: 8880027E
	s_or_saveexec_b64 s[0:1], s[0:1]                           // 00000000C098: BE802100
	v_add_u32_e32 v24, s71, v41                                // 00000000C09C: 68305247
	v_mov_b64_e32 v[26:27], 0                                  // 00000000C0A0: 7E347080
	s_xor_b64 exec, exec, s[0:1]                               // 00000000C0A4: 88FE007E
	s_cbranch_execz 142                                        // 00000000C0A8: BF88008E <allocate+0x2e4>
	s_lshr_b32 s2, s84, 30                                     // 00000000C0AC: 8F029E54
	s_add_i32 s2, s82, s2                                      // 00000000C0B0: 81020252
	s_ashr_i32 s8, s2, 2                                       // 00000000C0B4: 90088202
	s_cmp_gt_i32 s82, 3                                        // 00000000C0B8: BF028352
	s_cselect_b64 s[2:3], -1, 0                                // 00000000C0BC: 858280C1
	s_cmp_lt_i32 s82, 4                                        // 00000000C0C0: BF048452
	s_cbranch_scc1 42                                          // 00000000C0C4: BF85002A <allocate+0x170>
	s_cmp_lt_u32 s8, 2                                         // 00000000C0C8: BF0A8208
	s_cbranch_scc1 23                                          // 00000000C0CC: BF850017 <allocate+0x12c>
	s_and_b32 s6, s8, 0x1ffffffe                               // 00000000C0D0: 8606FF08 1FFFFFFE
	v_mov_b32_e32 v3, v24                                      // 00000000C0D8: 7E060318
	s_mov_b32 s4, 1                                            // 00000000C0DC: BE840081
	s_mov_b32 s5, 0                                            // 00000000C0E0: BE850080
	v_mov_b64_e32 v[4:5], v[42:43]                             // 00000000C0E4: 7E08712A
	s_mov_b32 s7, s6                                           // 00000000C0E8: BE870006
	v_add_u32_e32 v7, s4, v3                                   // 00000000C0EC: 680E0604
	v_add_u32_e32 v6, s5, v24                                  // 00000000C0F0: 680C3005
	s_add_i32 s5, s5, 2                                        // 00000000C0F4: 81058205
	s_add_i32 s4, s4, 2                                        // 00000000C0F8: 81048204
	s_add_i32 s7, s7, -2                                       // 00000000C0FC: 8107C207
	global_store_dwordx2 v[4:5], v[6:7], off                   // 00000000C100: DC748000 007F0604
	s_cmp_lg_u32 s7, 0                                         // 00000000C108: BF078007
	v_lshl_add_u64 v[4:5], v[4:5], 0, 8                        // 00000000C10C: D2080004 02210104
	s_cbranch_scc1 65525                                       // 00000000C114: BF85FFF5 <allocate+0xec>
	s_cmp_lg_u32 s8, s6                                        // 00000000C118: BF070608
	s_cselect_b64 s[4:5], -1, 0                                // 00000000C11C: 858480C1
	s_and_b64 vcc, exec, s[4:5]                                // 00000000C120: 86EA047E
	s_cbranch_vccnz 3                                          // 00000000C124: BF870003 <allocate+0x134>
	s_branch 17                                                // 00000000C128: BF820011 <allocate+0x170>
	s_mov_b32 s6, 0                                            // 00000000C12C: BE860080
	s_cbranch_execz 15                                         // 00000000C130: BF88000F <allocate+0x170>
	s_sub_i32 s4, s8, s6                                       // 00000000C134: 81840608
	s_add_i32 s71, s71, s6                                     // 00000000C138: 81470647
	s_lshl_b32 s6, s6, 2                                       // 00000000C13C: 8E068206
	s_mov_b32 s7, 0                                            // 00000000C140: BE870080
	v_add_u32_e32 v4, s71, v41                                 // 00000000C144: 68085247
	v_lshl_add_u64 v[2:3], v[42:43], 0, s[6:7]                 // 00000000C148: D2080002 0019012A
	s_add_i32 s4, s4, -1                                       // 00000000C150: 8104C104
	global_store_dword v[2:3], v4, off                         // 00000000C154: DC708000 007F0402
	v_add_u32_e32 v4, 1, v4                                    // 00000000C15C: 68080881
	s_cmp_eq_u32 s4, 0                                         // 00000000C160: BF068004
	v_lshl_add_u64 v[2:3], v[2:3], 0, 4                        // 00000000C164: D2080002 02110102
	s_cbranch_scc0 65528                                       // 00000000C16C: BF84FFF8 <allocate+0x150>
	s_lshr_b32 s4, s33, 30                                     // 00000000C170: 8F049E21
	s_add_i32 s4, s83, s4                                      // 00000000C174: 81040453
	s_ashr_i32 s9, s4, 2                                       // 00000000C178: 90098204
	s_cmp_gt_i32 s83, 3                                        // 00000000C17C: BF028353
	s_cselect_b64 s[4:5], -1, 0                                // 00000000C180: 858480C1
	s_cmp_lt_i32 s83, 4                                        // 00000000C184: BF048453
	s_cbranch_scc1 42                                          // 00000000C188: BF85002A <allocate+0x234>
	s_mov_b32 s6, 1                                            // 00000000C18C: BE860081
	s_cmp_lt_u32 s9, 2                                         // 00000000C190: BF0A8209
	v_lshlrev_b32_e32 v2, 1, v24                               // 00000000C194: 24043081
	s_cbranch_scc1 22                                          // 00000000C198: BF850016 <allocate+0x1f4>
	s_and_b32 s10, s9, 0x1ffffffe                              // 00000000C19C: 860AFF09 1FFFFFFE
	v_mov_b32_e32 v3, v2                                       // 00000000C1A4: 7E060302
	s_mov_b32 s7, 0                                            // 00000000C1A8: BE870080
	v_mov_b64_e32 v[4:5], v[0:1]                               // 00000000C1AC: 7E087100
	s_mov_b32 s11, s10                                         // 00000000C1B0: BE8B000A
	v_add_u32_e32 v7, s6, v3                                   // 00000000C1B4: 680E0606
	v_add_u32_e32 v6, s7, v2                                   // 00000000C1B8: 680C0407
	s_add_i32 s7, s7, 2                                        // 00000000C1BC: 81078207
	s_add_i32 s6, s6, 2                                        // 00000000C1C0: 81068206
	s_add_i32 s11, s11, -2                                     // 00000000C1C4: 810BC20B
	global_store_dwordx2 v[4:5], v[6:7], off                   // 00000000C1C8: DC748000 007F0604
	s_cmp_lg_u32 s11, 0                                        // 00000000C1D0: BF07800B
	v_lshl_add_u64 v[4:5], v[4:5], 0, 8                        // 00000000C1D4: D2080004 02210104
	s_cbranch_scc1 65525                                       // 00000000C1DC: BF85FFF5 <allocate+0x1b4>
	s_cmp_lg_u32 s9, s10                                       // 00000000C1E0: BF070A09
	s_cselect_b64 s[6:7], -1, 0                                // 00000000C1E4: 858680C1
	s_and_b64 vcc, exec, s[6:7]                                // 00000000C1E8: 86EA067E
	s_cbranch_vccnz 3                                          // 00000000C1EC: BF870003 <allocate+0x1fc>
	s_branch 16                                                // 00000000C1F0: BF820010 <allocate+0x234>
	s_mov_b32 s10, 0                                           // 00000000C1F4: BE8A0080
	s_cbranch_execz 14                                         // 00000000C1F8: BF88000E <allocate+0x234>
	s_sub_i32 s6, s9, s10                                      // 00000000C1FC: 81860A09
	v_add_u32_e32 v4, s10, v2                                  // 00000000C200: 6808040A
	s_lshl_b32 s10, s10, 2                                     // 00000000C204: 8E0A820A
	s_mov_b32 s11, 0                                           // 00000000C208: BE8B0080
	v_lshl_add_u64 v[2:3], v[22:23], 0, s[10:11]               // 00000000C20C: D2080002 00290116
	s_add_i32 s6, s6, -1                                       // 00000000C214: 8106C106
	global_store_dword v[2:3], v4, off                         // 00000000C218: DC708000 007F0402
	v_add_u32_e32 v4, 1, v4                                    // 00000000C220: 68080881
	s_cmp_eq_u32 s6, 0                                         // 00000000C224: BF068006
	v_lshl_add_u64 v[2:3], v[2:3], 0, 4                        // 00000000C228: D2080002 02110102
	s_cbranch_scc0 65528                                       // 00000000C230: BF84FFF8 <allocate+0x214>
	s_andn2_b64 vcc, exec, s[2:3]                              // 00000000C234: 89EA027E
	v_mov_b64_e32 v[2:3], 0                                    // 00000000C238: 7E047080
	s_cbranch_vccnz 13                                         // 00000000C23C: BF87000D <allocate+0x274>
	v_mov_b64_e32 v[2:3], 0                                    // 00000000C240: 7E047080
	v_mov_b32_e32 v5, 0                                        // 00000000C244: 7E0A0280
	v_mov_b64_e32 v[6:7], v[42:43]                             // 00000000C248: 7E0C712A
	global_load_dword v4, v[6:7], off                          // 00000000C24C: DC508000 047F0006
	s_add_i32 s8, s8, -1                                       // 00000000C254: 8108C108
	v_lshl_add_u64 v[6:7], v[6:7], 0, 4                        // 00000000C258: D2080006 02110106
	s_cmp_eq_u32 s8, 0                                         // 00000000C260: BF068008
	s_waitcnt vmcnt(0)                                         // 00000000C264: BF8C0F70
	v_lshl_add_u64 v[2:3], v[2:3], 0, v[4:5]                   // 00000000C268: D2080002 04110102
	s_cbranch_scc0 65526                                       // 00000000C270: BF84FFF6 <allocate+0x24c>
	s_andn2_b64 vcc, exec, s[4:5]                              // 00000000C274: 89EA047E
	s_cbranch_vccnz 11                                         // 00000000C278: BF87000B <allocate+0x2a8>
	v_mov_b32_e32 v5, 0                                        // 00000000C27C: 7E0A0280
	global_load_dword v4, v[0:1], off                          // 00000000C280: DC508000 047F0000
	s_add_i32 s9, s9, -1                                       // 00000000C288: 8109C109
	v_lshl_add_u64 v[0:1], v[0:1], 0, 4                        // 00000000C28C: D2080000 02110100
	s_cmp_eq_u32 s9, 0                                         // 00000000C294: BF068009
	s_waitcnt vmcnt(0)                                         // 00000000C298: BF8C0F70
	v_lshl_add_u64 v[2:3], v[2:3], 0, v[4:5]                   // 00000000C29C: D2080002 04110102
	s_cbranch_scc0 65526                                       // 00000000C2A4: BF84FFF6 <allocate+0x280>
	v_and_b32_e32 v0, 0xfff, v22                               // 00000000C2A8: 26002CFF 00000FFF
	v_mov_b32_e32 v1, 0                                        // 00000000C2B0: 7E020280
	v_cmp_eq_u64_e32 vcc, 0, v[0:1]                            // 00000000C2B4: 7DD40080
	v_bfrev_b32_e32 v1, 1                                      // 00000000C2B8: 7E025881
	v_or3_b32 v26, 0, 0, v2                                    // 00000000C2BC: D202001A 04090080
	v_cndmask_b32_e64 v0, 0, 2.0, vcc                          // 00000000C2C4: D1000000 01A9E880
	v_cmp_eq_u64_e32 vcc, v[42:43], v[22:23]                   // 00000000C2CC: 7DD42D2A
	s_nop 1                                                    // 00000000C2D0: BF800001
	v_cndmask_b32_e64 v1, v1, 0, vcc                           // 00000000C2D4: D1000001 01A90101
	v_or3_b32 v27, v0, v1, v3                                  // 00000000C2DC: D202001B 040E0300
	s_or_b64 exec, exec, s[0:1]                                // 00000000C2E4: 87FE007E
	s_load_dwordx2 s[22:23], s[80:81], 0x0                     // 00000000C2E8: C00605A8 00000000
	s_add_u32 s8, s80, 16                                      // 00000000C2F0: 80089050
	s_addc_u32 s9, s81, 0                                      // 00000000C2F4: 82098051
	s_getpc_b64 s[24:25]                                       // 00000000C2F8: BE981C00
	s_add_u32 s24, s24, 0xfffff4dc                             // 00000000C2FC: 8018FF18 FFFFF4DC
	s_addc_u32 s25, s25, -1                                    // 00000000C304: 8219FF19 FFFFFFFF
	v_mov_b64_e32 v[0:1], v[42:43]                             // 00000000C30C: 7E00712A
	s_swappc_b64 s[30:31], s[24:25]                            // 00000000C310: BE9E1E18
	v_mov_b32_e32 v0, v22                                      // 00000000C314: 7E000316
	v_mov_b32_e32 v1, v23                                      // 00000000C318: 7E020317
	s_swappc_b64 s[30:31], s[24:25]                            // 00000000C31C: BE9E1E18
	v_ashrrev_i32_e32 v25, 31, v24                             // 00000000C320: 2232309F
	v_lshl_add_u64 v[0:1], v[24:25], 3, s[22:23]               // 00000000C324: D2080000 00590718
	global_store_dwordx2 v[0:1], v[26:27], off                 // 00000000C32C: DC748000 007F1A00
	s_endpgm                                                   // 00000000C334: BF810000
