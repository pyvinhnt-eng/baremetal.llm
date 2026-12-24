  0[03820000_00000008] shps #l8
  1[02820000_00000007] getone #l8
  2[46f000c3_20021009] shr.b r48.w, c2.y, 2
  3[421000c4_27ff100b] add.u r49.x, c2.w, -1
  4[00001000_00000000] (ss)nop
  5[c7060010_01800186] stc.u32 c[16], r48.w, 1
  6[c7060011_01800188] stc.u32 c[17], r49.x, 1
  7[14021000_00000000] (sy)(ss)shpe
  8[4ed000c0_200600c0] l8:
  8[4ed000c0_200600c0] (jp)shl.b r48.x, r48.x, 6
  9[46d000c1_200200c1] shl.b r48.y, r48.y, 2
 10[429040ca_100b00c1] cmps.u.lt hr50.z, r48.y, c2.w
 11[20244003_00000008] mov.f32f32 r0.w, c2.x
 12[42101004_000000c0] (ss)add.u r1.x, r48.x, r0.x
 13[42ad00f9_200000ca] (nop2) cmps.s.ne p0.y, hr50.z, h(0)
 14[46d80805_20020004] (nop3) shl.b r1.y, r1.x, 2
 15[429000f8_100a0005] cmps.u.lt p0.x, r1.y, c2.z
 16[4290400c_100a0005] cmps.u.lt hr3.x, r1.y, c2.z
 17[00b00000_0000062a] br !p0.y, #l1595
 18[204cc0c6_00000000] mov.u32u32 r49.z, 0
 19[42100004_00041010] add.u r1.x, c4.x, r1.x
 20[204cc007_00000000] mov.u32u32 r1.w, 0
 21[204cc016_00000000] mov.u32u32 r5.z, 0
 22[204cc015_00000000] mov.u32u32 r5.y, 0
 23[204cc014_00000000] mov.u32u32 r5.x, 0
 24[204cc013_00000000] mov.u32u32 r4.w, 0
 25[204cc012_00000000] mov.u32u32 r4.z, 0
 26[204cc011_00000000] mov.u32u32 r4.y, 0
 27[204cc010_00000000] mov.u32u32 r4.x, 0
 28[204cc00f_00000000] mov.u32u32 r3.w, 0
 29[204cc00e_00000000] mov.u32u32 r3.z, 0
 30[204cc00d_00000000] mov.u32u32 r3.y, 0
 31[204cc00c_00000000] mov.u32u32 r3.x, 0
 32[204cc00b_00000000] mov.u32u32 r2.w, 0
 33[204cc00a_00000000] mov.u32u32 r2.z, 0
 34[204cc009_00000000] mov.u32u32 r2.y, 0
 35[204cc008_00000000] mov.u32u32 r2.x, 0
 36[429340ce_100800c6] l36:
 36[429340ce_100800c6] cmps.u.ge hr51.z, r49.z, c2.x
 37[42ad18f9_200000ce] (ss)(nop3) cmps.s.ne p0.y, hr51.z, h(0)
 38[00000200_00000000] (rpt2)nop
 39[00a00000_000004b1] br p0.y, #l1240
 40[425000c8_00c61008] sub.u r50.x, c2.x, r49.z
 41[42d000c8_00c82010] min.u r50.x, 16, r50.x
 42[e09a0000_00000000] fence.r.w
 43[300cd017_00000000] (sy)(ss)mov.u32u32 r5.w, r0.x
 44[e0420000_00000000] bar.g
 45[10001000_00000000] (sy)(ss)nop
 46[465000c9_204c00c8] l46:
 46[465000c9_204c00c8] mull.u r50.y, r50.x, 76
 47[46580818_201300c8] (nop3) mull.u r6.x, r50.x, 19
 48[200cc0ca_00000018] mov.u32u32 r50.z, r6.x
 49[429b18f9_00c90017] (ss)(nop3) cmps.u.ge p0.y, r5.w, r50.y
 50[00000200_00000000] (rpt2)nop
 51[00a00000_00000098] br p0.y, #l203
 52[200c40cb_000000ca] cov.u32f32 r50.w, r50.z
 53[43900019_10210017] and.b r6.y, r5.w, c8.y
 54[46f0001a_20100017] shr.b r6.z, r5.w, 16
 55[801010cb_000000cb] (ss)rcp r50.w, r50.w
 56[407010cb_102000cb] (ss)mul.f r50.w, r50.w, c8.x
 57[2004c0cb_000000cb] cov.f32u32 r50.w, r50.w
 58[46f000cc_201000cb] shr.b r51.x, r50.w, 16
 59[439000cd_102100cb] and.b r51.y, r50.w, c8.y
 60[46f000ce_201000cb] shr.b r51.z, r50.w, 16
 61[465000cf_00cb00ca] mull.u r51.w, r50.z, r50.w
 62[465000cc_00cc00ca] mull.u r51.x, r50.z, r51.x
 63[46d000cc_201000cc] shl.b r51.x, r51.x, 16
 64[46f000ca_201000ca] shr.b r50.z, r50.z, 16
 65[421000cc_00cf00cc] add.u r51.x, r51.x, r51.w
 66[465000ca_00ca00cb] mull.u r50.z, r50.w, r50.z
 67[46d000ca_201000ca] shl.b r50.z, r50.z, 16
 68[421000ca_00cc00ca] add.u r50.z, r50.z, r51.x
 69[435000ca_000040ca] absneg.s r50.z, (neg)r50.z
 70[439000d0_102100ca] and.b r52.x, r50.z, c8.y
 71[465000d1_00d000cd] mull.u r52.y, r51.y, r52.x
 72[46f000ca_201000ca] shr.b r50.z, r50.z, 16
 73[46f000d1_201000d1] shr.b r52.y, r52.y, 16
 74[465000d0_00d000ce] mull.u r52.x, r51.z, r52.x
 75[465000cd_00ca00cd] mull.u r51.y, r51.y, r50.z
 76[421000d0_00d100d0] add.u r52.x, r52.x, r52.y
 77[465000ce_00ca00ce] mull.u r51.z, r51.z, r50.z
 78[439000d2_102100d0] and.b r52.z, r52.x, c8.y
 79[421000cd_00d200cd] add.u r51.y, r51.y, r52.z
 80[46f000d0_201000d0] shr.b r52.x, r52.x, 16
 81[46f000cd_201000cd] shr.b r51.y, r51.y, 16
 82[421000cd_00d000cd] add.u r51.y, r51.y, r52.x
 83[421000ce_00cd00ce] add.u r51.z, r51.z, r51.y
 84[421000cb_00ce00cb] add.u r50.w, r50.w, r51.z
 85[439000d3_102100cb] and.b r52.w, r50.w, c8.y
 86[46f800cb_201000cb] (nop2) shr.b r50.w, r50.w, 16
 87[4650101b_00d30019] (ss)mull.u r6.w, r6.y, r52.w
 88[4650001c_00d3001a] mull.u r7.x, r6.z, r52.w
 89[46500019_00cb0019] mull.u r6.y, r6.y, r50.w
 90[4650001a_00cb001a] mull.u r6.z, r6.z, r50.w
 91[46f8081b_2010001b] (nop3) shr.b r6.w, r6.w, 16
 92[4218081c_001b001c] (nop3) add.u r7.x, r7.x, r6.w
 93[4390001d_1021001c] and.b r7.y, r7.x, c8.y
 94[46f8001c_2010001c] (nop2) shr.b r7.x, r7.x, 16
 95[42180819_001d0019] (nop3) add.u r6.y, r6.y, r7.y
 96[46f80819_20100019] (nop3) shr.b r6.y, r6.y, 16
 97[42180819_001c0019] (nop3) add.u r6.y, r6.y, r7.x
 98[4218081a_0019001a] (nop3) add.u r6.z, r6.z, r6.y
 99[4650081e_0018001a] (nop1) mull.u r7.z, r6.z, r6.x
100[618c081e_001e001a] (nop1) madsh.m16 r7.z, r6.z, r6.x, r7.z
101[618d081e_001e8018] (nop3) madsh.m16 r7.z, r6.x, r6.z, r7.z
102[4258081e_001e0017] (nop3) sub.u r7.z, r5.w, r7.z
103[4293403e_0018001e] cmps.u.ge hr15.z, r7.z, r6.x
104[42580020_0018001e] (nop2) sub.u r8.x, r7.z, r6.x
105[2008c021_0000003e] cov.u16u32 r8.y, hr15.z
106[20094022_0000003e] cov.u16s32 r8.z, hr15.z
107[00000100_00000000] (rpt1)nop
108[64908020_001e0020] sel.b32 r8.x, r8.x, r8.y, r7.z
109[4218001a_0022001a] (nop2) add.u r6.z, r6.z, r8.z
110[42934046_00180020] cmps.u.ge hr17.z, r8.x, r6.x
111[42580018_00180020] (nop2) sub.u r6.x, r8.x, r6.x
112[2008c024_00000046] cov.u16u32 r9.x, hr17.z
113[20094025_00000046] cov.u16s32 r9.y, hr17.z
114[00000100_00000000] (rpt1)nop
115[64920018_00200018] sel.b32 r6.x, r6.x, r9.x, r8.x
116[4218001a_0025001a] (nop2) add.u r6.z, r6.z, r9.y
117[42100426_20010018] add.u (sat)r9.z, r6.x, 1
118[42180027_001a00c1] (nop2) add.u r9.w, r48.y, r6.z
119[43900028_10210026] and.b r10.x, r9.z, c8.y
120[46f00026_20100026] shr.b r9.z, r9.z, 16
121[42d00827_10110027] (nop1) min.u r9.w, r9.w, c4.y
122[4650002a_10240028] mull.u r10.z, r10.x, c9.x
123[4650002c_10240026] mull.u r11.x, r9.z, c9.x
124[4650002b_10230028] mull.u r10.w, r10.x, c8.w
125[4650002d_10230026] mull.u r11.y, r9.z, c8.w
126[46f0002a_2010002a] shr.b r10.z, r10.z, 16
127[46500829_10080027] (nop1) mull.u r10.y, r9.w, c2.x
128[61818029_00290027] madsh.m16 r10.y, r9.w, r0.w, r10.y
129[4210002c_002a002c] add.u r11.x, r11.x, r10.z
130[61938027_00299008] (nop2) madsh.m16 r9.w, c2.x, r9.w, r10.y
131[4390002e_1021002c] and.b r11.z, r11.x, c8.y
132[46f0002c_2010002c] shr.b r11.x, r11.x, 16
133[42100827_00c60027] (nop1) add.u r9.w, r9.w, r49.z
134[4218082b_002e002b] (nop3) add.u r10.w, r10.w, r11.z
135[46f8082b_2010002b] (nop3) shr.b r10.w, r10.w, 16
136[4218082b_002c002b] (nop3) add.u r10.w, r10.w, r11.x
137[4218082d_002b002d] (nop3) add.u r11.y, r11.y, r10.w
138[46f8082d_2004002d] (nop3) shr.b r11.y, r11.y, 4
139[4650002f_2013002d] mull.u r11.w, r11.y, 19
140[42100027_002d0027] add.u r9.w, r9.w, r11.y
141[6196882f_002f9022] (nop3) madsh.m16 r11.w, c8.z, r11.y, r11.w
142[42580818_002f0018] (nop3) sub.u r6.x, r6.x, r11.w
143[429808f9_20100018] (nop3) cmps.u.lt p0.y, r6.x, 16
144[00000200_00000000] (rpt2)nop
145[00b00000_0000000c] br !p0.y, #l157
146[46500030_20490027] mull.u r12.x, r9.w, 73
147[46d00031_20020018] shl.b r12.y, r6.x, 2
148[61938027_00301025] madsh.m16 r9.w, c9.y, r9.w, r12.x
149[202cc032_00000004] mov.u32u32 r12.z, c1.x
150[202cc033_00000005] mov.u32u32 r12.w, c1.y
151[00000000_00000000] nop
152[42180827_00272001] (nop3) add.u r9.w, 1, r9.w
153[42180827_00310027] (nop3) add.u r9.w, r9.w, r12.y
154[00000200_00000000] (rpt2)nop
155[c0060034_04cc804f] ldg.a.u32 r13.x, g[r12.z+(r9.w<<2)], 4
156[01000000_00000023] jump #l191
157[4abc08f9_20100018] l157:
157[4abc08f9_20100018] (jp)(nop3) cmps.s.eq p0.y, r6.x, 16
158[00000200_00000000] (rpt2)nop
159[00b00000_0000000a] br !p0.y, #l169
160[46500038_20490027] mull.u r14.x, r9.w, 73
161[202cc039_00000004] mov.u32u32 r14.y, c1.x
162[61938027_00381025] madsh.m16 r9.w, c9.y, r9.w, r14.x
163[202cc03a_00000005] mov.u32u32 r14.z, c1.y
164[00000100_00000000] (rpt1)nop
165[42180827_00272041] (nop3) add.u r9.w, 65, r9.w
166[00000200_00000000] (rpt2)nop
167[c0060034_04ce404f] ldg.a.u32 r13.x, g[r14.y+(r9.w<<2)], 4
168[01000000_00000017] jump #l191
169[4abc08f8_20110018] l169:
169[4abc08f8_20110018] (jp)(nop3) cmps.s.eq p0.x, r6.x, 17
170[00000200_00000000] (rpt2)nop
171[06820000_00000000] predt
172[4650003b_20490027] mull.u r14.w, r9.w, 73
173[202cc03c_00000004] mov.u32u32 r15.x, c1.x
174[61938027_003b1025] madsh.m16 r9.w, c9.y, r9.w, r14.w
175[202cc03d_00000005] mov.u32u32 r15.y, c1.y
176[00000100_00000000] (rpt1)nop
177[42180827_00272045] (nop3) add.u r9.w, 69, r9.w
178[00000200_00000000] (rpt2)nop
179[c0060034_04cf004f] ldg.a.u32 r13.x, g[r15.x+(r9.w<<2)], 4
180[07020000_00000000] predf
181[4650003e_20490027] mull.u r15.z, r9.w, 73
182[202cc03f_00000004] mov.u32u32 r15.w, c1.x
183[202cc040_00000005] mov.u32u32 r16.x, c1.y
184[61938027_003e1025] madsh.m16 r9.w, c9.y, r9.w, r15.z
185[204cc037_00000000] mov.u32u32 r13.w, 0
186[204cc036_00000000] mov.u32u32 r13.z, 0
187[204cc035_00000000] mov.u32u32 r13.y, 0
188[00000200_00000000] (rpt2)nop
189[c0060034_01cfc04f] ldg.a.u32 r13.x, g[r15.w+(r9.w<<2)], 1
190[07820000_00000000] prede
191[08000600_00000000] l191:
191[08000600_00000000] (jp)(rpt6)nop
192[46d0001a_2004001a] shl.b r6.z, r6.z, 4
193[42100017_20400017] add.u r5.w, r5.w, 64
194[429008f8_100a0005] (nop1) cmps.u.lt p0.x, r1.y, c2.z
195[4218081a_002d001a] (nop3) add.u r6.z, r6.z, r11.y
196[46500841_2013001a] (nop1) mull.u r16.y, r6.z, 19
197[618d081a_00419022] (nop3) madsh.m16 r6.z, c8.z, r6.z, r16.y
198[4218081a_0018001a] (nop3) add.u r6.z, r6.z, r6.x
199[46d8081a_2004001a] (nop3) shl.b r6.z, r6.z, 4
200[00000200_00000000] (rpt2)nop
201[d1063500_04800068] (sy)stl.u32 l[r6.z], r13.x, 4
202[01000000_ffffff64] jump #l46
203[280cc0d4_000000c6] l203:
203[280cc0d4_000000c6] (jp)mov.u32u32 r53.x, r49.z
204[e09a0000_00000000] fence.r.w
205[f0421000_00000000] (sy)(ss)bar.g
206[10001000_00000000] (sy)(ss)nop
207[421000d5_00c800c6] l207:
207[421000d5_00c800c6] add.u r53.y, r49.z, r50.x
208[429040c0_00d500d4] cmps.u.lt hr48.x, r53.x, r53.y
209[42ad18f9_200000c0] (ss)(nop3) cmps.s.ne p0.y, hr48.x, h(0)
210[00000200_00000000] (rpt2)nop
211[00906020_00000403] brao !p0.x, !p0.y, #l1238
212[425000c2_00c600d4] sub.u r48.z, r53.x, r49.z
213[421000d1_00d42010] add.u r52.y, 16, r53.x
214[421000d2_00d42020] add.u r52.z, 32, r53.x
215[421000d3_00d42030] add.u r52.w, 48, r53.x
216[46f001c3_201000c2] (rpt1)shr.b r48.w, r48.z, 16
217[465000cd_201300c2] mull.u r51.y, r48.z, 19
218[465000ce_213000c2] mull.u r51.z, r48.z, 304
219[425000d5_00c600d1] sub.u r53.y, r52.y, r49.z
220[425000db_00c600d2] sub.u r54.w, r52.z, r49.z
221[465000c9_00c32013] mull.u r50.y, 19, r48.w
222[465000ca_00c42130] mull.u r50.z, 304, r49.x
223[46f001d8_201000d5] (rpt1)shr.b r54.x, r53.y, 16
224[46d000cc_201000ca] shl.b r51.x, r50.z, 16
225[465000dc_00d82013] mull.u r55.x, 19, r54.x
226[465000dd_00d92130] mull.u r55.y, 304, r54.y
227[421000d0_00ce00cc] add.u r52.x, r51.x, r51.z
228[465000ca_213000d5] mull.u r50.z, r53.y, 304
229[46d009c2_201000dc] (rpt1)shl.b r48.z, (r)r55.x, 16
230[465000cc_213000db] mull.u r51.x, r54.w, 304
231[425000dc_00c600d3] sub.u r55.x, r52.w, r49.z
232[421000d7_00ca00c3] add.u r53.w, r48.w, r50.z
233[46f000dd_201000db] shr.b r55.y, r54.w, 16
234[465000ca_213000dc] mull.u r50.z, r55.x, 304
235[465000df_00dd2130] mull.u r55.w, 304, r55.y
236[46d000c5_201000df] shl.b r49.y, r55.w, 16
237[421000d9_00cc00c5] add.u r54.y, r49.y, r51.x
238[46f000df_201000dc] shr.b r55.w, r55.x, 16
239[465000c3_00df2130] mull.u r48.w, 304, r55.w
240[46d000c5_201000c3] shl.b r49.y, r48.w, 16
241[421000cc_00ca00c5] add.u r51.x, r49.y, r50.z
242[46f000da_201000db] shr.b r54.z, r54.w, 16
243[46d000cb_201000c9] shl.b r50.w, r50.y, 16
244[465000de_00da2013] mull.u r55.z, 19, r54.z
245[421000cf_00cd00cb] add.u r51.w, r50.w, r51.y
246[465000c9_201300d5] mull.u r50.y, r53.y, 19
247[46d000c4_201000de] shl.b r49.x, r55.z, 16
248[465000cb_201300db] mull.u r50.w, r54.w, 19
249[204cc0cd_00000000] mov.u32u32 r51.y, 0
250[421000d6_00c900c2] add.u r53.z, r48.z, r50.y
251[46f000de_201000dc] shr.b r55.z, r55.x, 16
252[421000d8_00cb00c4] add.u r54.x, r49.x, r50.w
253[465000c9_201300dc] mull.u r50.y, r55.x, 19
254[465000c2_00de2013] mull.u r48.z, 19, r55.z
255[46d000c4_201000c2] shl.b r49.x, r48.z, 16
256[421000cb_00c900c4] add.u r50.w, r49.x, r50.y
257[46500042_10080004] mull.u r16.z, r1.x, c2.x
258[202cc043_00000000] mov.u32u32 r16.w, c0.x
259[61818042_00420004] madsh.m16 r16.z, r1.x, r0.w, r16.z
260[202cc044_00000001] mov.u32u32 r17.x, c0.y
261[61820042_00421008] madsh.m16 r16.z, c2.x, r1.x, r16.z
262[204cc091_00000000] mov.u32u32 r36.y, 0
263[200cd049_000000d0] (ss)mov.u32u32 r18.y, r52.x
264[200cc05b_000000d7] mov.u32u32 r22.w, r53.w
265[200cc05c_000000d9] mov.u32u32 r23.x, r54.y
266[200cc072_000000cc] mov.u32u32 r28.z, r51.x
267[42100042_00d40042] add.u r16.z, r16.z, r53.x
268[421000d4_00d42001] add.u r53.x, 1, r53.x
269[204cc0a0_00000000] mov.u32u32 r40.x, 0
270[204cc09f_00000000] mov.u32u32 r39.w, 0
271[c046004a_04924201] ldl.u32 r18.z, l[r18.y+256], 4
272[c046004e_04924221] ldl.u32 r19.z, l[r18.y+272], 4
273[c0460052_01924241] ldl.u32 r20.z, l[r18.y+288], 1
274[204cc09e_00000000] mov.u32u32 r39.z, 0
275[c046005d_0496c201] ldl.u32 r23.y, l[r22.w+256], 4
276[c0460061_0496c221] ldl.u32 r24.y, l[r22.w+272], 4
277[c0460065_0196c241] ldl.u32 r25.y, l[r22.w+288], 1
278[204cc09d_00000000] mov.u32u32 r39.y, 0
279[c046006e_04970201] ldl.u32 r27.z, l[r23.x+256], 4
280[c0460073_04970221] ldl.u32 r28.w, l[r23.x+272], 4
281[c046007b_01970241] ldl.u32 r30.w, l[r23.x+288], 1
282[204cc09c_00000000] mov.u32u32 r39.x, 0
283[c0460080_049c8201] ldl.u32 r32.x, l[r28.z+256], 4
284[c0460084_049c8221] ldl.u32 r33.x, l[r28.z+272], 4
285[c0460088_019c8241] ldl.u32 r34.x, l[r28.z+288], 1
286[204cc09b_00000000] mov.u32u32 r38.w, 0
287[c0060045_04d0e085] ldg.a.u32 r17.y, g[r16.w+(r16.z<<4)], 4
288[204cc09a_00000000] mov.u32u32 r38.z, 0
289[204cc099_00000000] mov.u32u32 r38.y, 0
290[204cc098_00000000] mov.u32u32 r38.x, 0
291[204cc097_00000000] mov.u32u32 r37.w, 0
292[204cc096_00000000] mov.u32u32 r37.z, 0
293[204cc095_00000000] mov.u32u32 r37.y, 0
294[204cc094_00000000] mov.u32u32 r37.x, 0
295[204cc093_00000000] mov.u32u32 r36.w, 0
296[46d01053_2010004a] (ss)shl.b r20.w, r18.z, 16
297[46d00066_2010005d] shl.b r25.z, r23.y, 16
298[46d00077_2010006e] shl.b r29.w, r27.z, 16
299[46d00089_20100080] shl.b r34.y, r32.x, 16
300[46d00054_2010004b] shl.b r21.x, r18.w, 16
301[46d00067_2010005e] shl.b r25.w, r23.z, 16
302[46d00078_2010006f] shl.b r30.x, r27.w, 16
303[46d0008a_20100081] shl.b r34.z, r32.y, 16
304[47100053_20100053] ashr.b r20.w, r20.w, 16
305[4710004a_2010004a] ashr.b r18.z, r18.z, 16
306[47100066_20100066] ashr.b r25.z, r25.z, 16
307[4710005d_2010005d] ashr.b r23.y, r23.y, 16
308[47100077_20100077] ashr.b r29.w, r29.w, 16
309[4710006e_2010006e] ashr.b r27.z, r27.z, 16
310[47100089_20100089] ashr.b r34.y, r34.y, 16
311[47100080_20100080] ashr.b r32.x, r32.x, 16
312[47100054_20100054] ashr.b r21.x, r21.x, 16
313[47100067_20100067] ashr.b r25.w, r25.w, 16
314[47100078_20100078] ashr.b r30.x, r30.x, 16
315[4710008a_2010008a] ashr.b r34.z, r34.z, 16
316[42100053_004a0053] add.u r20.w, r20.w, r18.z
317[42100066_005d0066] add.u r25.z, r25.z, r23.y
318[42100077_006e0077] add.u r29.w, r29.w, r27.z
319[42100089_00800089] add.u r34.y, r34.y, r32.x
320[46d00055_2010004c] shl.b r21.y, r19.x, 16
321[46d00068_2010005f] shl.b r26.x, r23.w, 16
322[46d00079_20100070] shl.b r30.y, r28.x, 16
323[46d0008b_20100082] shl.b r34.w, r32.z, 16
324[4710004b_2010004b] ashr.b r18.w, r18.w, 16
325[4710005e_2010005e] ashr.b r23.z, r23.z, 16
326[4710006f_2010006f] ashr.b r27.w, r27.w, 16
327[47100081_20100081] ashr.b r32.y, r32.y, 16
328[42100053_00540053] add.u r20.w, r20.w, r21.x
329[42100066_00670066] add.u r25.z, r25.z, r25.w
330[42100077_00780077] add.u r29.w, r29.w, r30.x
331[42100089_008a0089] add.u r34.y, r34.y, r34.z
332[47100055_20100055] ashr.b r21.y, r21.y, 16
333[47100068_20100068] ashr.b r26.x, r26.x, 16
334[47100079_20100079] ashr.b r30.y, r30.y, 16
335[4710008b_2010008b] ashr.b r34.w, r34.w, 16
336[42100053_004b0053] add.u r20.w, r20.w, r18.w
337[42100066_005e0066] add.u r25.z, r25.z, r23.z
338[42100077_006f0077] add.u r29.w, r29.w, r27.w
339[42100089_00810089] add.u r34.y, r34.y, r32.y
340[46d00056_2010004d] shl.b r21.z, r19.y, 16
341[46d00069_20100060] shl.b r26.y, r24.x, 16
342[46d0007a_20100071] shl.b r30.z, r28.y, 16
343[46d0008c_20100083] shl.b r35.x, r32.w, 16
344[4710004c_2010004c] ashr.b r19.x, r19.x, 16
345[4710005f_2010005f] ashr.b r23.w, r23.w, 16
346[47100070_20100070] ashr.b r28.x, r28.x, 16
347[47100082_20100082] ashr.b r32.z, r32.z, 16
348[42100053_00550053] add.u r20.w, r20.w, r21.y
349[42100066_00680066] add.u r25.z, r25.z, r26.x
350[42100077_00790077] add.u r29.w, r29.w, r30.y
351[42100089_008b0089] add.u r34.y, r34.y, r34.w
352[47100056_20100056] ashr.b r21.z, r21.z, 16
353[47100069_20100069] ashr.b r26.y, r26.y, 16
354[4710007a_2010007a] ashr.b r30.z, r30.z, 16
355[4710008c_2010008c] ashr.b r35.x, r35.x, 16
356[42100053_004c0053] add.u r20.w, r20.w, r19.x
357[42100066_005f0066] add.u r25.z, r25.z, r23.w
358[42100077_00700077] add.u r29.w, r29.w, r28.x
359[42100089_00820089] add.u r34.y, r34.y, r32.z
360[46d00057_2010004e] shl.b r21.w, r19.z, 16
361[46d0006a_20100061] shl.b r26.z, r24.y, 16
362[46d0007c_20100073] shl.b r31.x, r28.w, 16
363[46d0008d_20100084] shl.b r35.y, r33.x, 16
364[4710004d_2010004d] ashr.b r19.y, r19.y, 16
365[47100060_20100060] ashr.b r24.x, r24.x, 16
366[47100071_20100071] ashr.b r28.y, r28.y, 16
367[47100083_20100083] ashr.b r32.w, r32.w, 16
368[42100053_00560053] add.u r20.w, r20.w, r21.z
369[42100066_00690066] add.u r25.z, r25.z, r26.y
370[42100077_007a0077] add.u r29.w, r29.w, r30.z
371[42100089_008c0089] add.u r34.y, r34.y, r35.x
372[47100057_20100057] ashr.b r21.w, r21.w, 16
373[4710006a_2010006a] ashr.b r26.z, r26.z, 16
374[4710007c_2010007c] ashr.b r31.x, r31.x, 16
375[4710008d_2010008d] ashr.b r35.y, r35.y, 16
376[42100053_004d0053] add.u r20.w, r20.w, r19.y
377[42100066_00600066] add.u r25.z, r25.z, r24.x
378[42100077_00710077] add.u r29.w, r29.w, r28.y
379[42100089_00830089] add.u r34.y, r34.y, r32.w
380[46d00058_2010004f] shl.b r22.x, r19.w, 16
381[46d0006b_20100062] shl.b r26.w, r24.z, 16
382[46d0007d_20100074] shl.b r31.y, r29.x, 16
383[46d0008e_20100085] shl.b r35.z, r33.y, 16
384[4710004e_2010004e] ashr.b r19.z, r19.z, 16
385[47100061_20100061] ashr.b r24.y, r24.y, 16
386[47100073_20100073] ashr.b r28.w, r28.w, 16
387[47100084_20100084] ashr.b r33.x, r33.x, 16
388[42100053_00570053] add.u r20.w, r20.w, r21.w
389[42100066_006a0066] add.u r25.z, r25.z, r26.z
390[42100077_007c0077] add.u r29.w, r29.w, r31.x
391[42100089_008d0089] add.u r34.y, r34.y, r35.y
392[47100058_20100058] ashr.b r22.x, r22.x, 16
393[4710006b_2010006b] ashr.b r26.w, r26.w, 16
394[4710007d_2010007d] ashr.b r31.y, r31.y, 16
395[4710008e_2010008e] ashr.b r35.z, r35.z, 16
396[42100053_004e0053] add.u r20.w, r20.w, r19.z
397[42100066_00610066] add.u r25.z, r25.z, r24.y
398[42100077_00730077] add.u r29.w, r29.w, r28.w
399[42100089_00840089] add.u r34.y, r34.y, r33.x
400[46d00059_20100050] shl.b r22.y, r20.x, 16
401[46d0006c_20100063] shl.b r27.x, r24.w, 16
402[46d0007e_20100075] shl.b r31.z, r29.y, 16
403[46d0008f_20100086] shl.b r35.w, r33.z, 16
404[4710004f_2010004f] ashr.b r19.w, r19.w, 16
405[47100062_20100062] ashr.b r24.z, r24.z, 16
406[47100074_20100074] ashr.b r29.x, r29.x, 16
407[47100085_20100085] ashr.b r33.y, r33.y, 16
408[42100053_00580053] add.u r20.w, r20.w, r22.x
409[42100066_006b0066] add.u r25.z, r25.z, r26.w
410[42100077_007d0077] add.u r29.w, r29.w, r31.y
411[42100089_008e0089] add.u r34.y, r34.y, r35.z
412[47100059_20100059] ashr.b r22.y, r22.y, 16
413[4710006c_2010006c] ashr.b r27.x, r27.x, 16
414[4710007e_2010007e] ashr.b r31.z, r31.z, 16
415[4710008f_2010008f] ashr.b r35.w, r35.w, 16
416[42100053_004f0053] add.u r20.w, r20.w, r19.w
417[42100066_00620066] add.u r25.z, r25.z, r24.z
418[42100077_00740077] add.u r29.w, r29.w, r29.x
419[42100089_00850089] add.u r34.y, r34.y, r33.y
420[46d0005a_20100051] shl.b r22.z, r20.y, 16
421[46d0006d_20100064] shl.b r27.y, r25.x, 16
422[46d0007f_20100076] shl.b r31.w, r29.z, 16
423[46d00090_20100087] shl.b r36.x, r33.w, 16
424[47100050_20100050] ashr.b r20.x, r20.x, 16
425[47100063_20100063] ashr.b r24.w, r24.w, 16
426[47100075_20100075] ashr.b r29.y, r29.y, 16
427[47100086_20100086] ashr.b r33.z, r33.z, 16
428[42100053_00590053] add.u r20.w, r20.w, r22.y
429[42100066_006c0066] add.u r25.z, r25.z, r27.x
430[42100077_007e0077] add.u r29.w, r29.w, r31.z
431[42100089_008f0089] add.u r34.y, r34.y, r35.w
432[4710005a_2010005a] ashr.b r22.z, r22.z, 16
433[4710006d_2010006d] ashr.b r27.y, r27.y, 16
434[4710007f_2010007f] ashr.b r31.w, r31.w, 16
435[47100090_20100090] ashr.b r36.x, r36.x, 16
436[42100053_00500053] add.u r20.w, r20.w, r20.x
437[42100066_00630066] add.u r25.z, r25.z, r24.w
438[42100077_00750077] add.u r29.w, r29.w, r29.y
439[42100089_00860089] add.u r34.y, r34.y, r33.z
440[47100051_20100051] ashr.b r20.y, r20.y, 16
441[47100064_20100064] ashr.b r25.x, r25.x, 16
442[47100076_20100076] ashr.b r29.z, r29.z, 16
443[47100087_20100087] ashr.b r33.w, r33.w, 16
444[42100053_005a0053] add.u r20.w, r20.w, r22.z
445[42100066_006d0066] add.u r25.z, r25.z, r27.y
446[42100077_007f0077] add.u r29.w, r29.w, r31.w
447[42100089_00900089] add.u r34.y, r34.y, r36.x
448[204cc092_00000000] mov.u32u32 r36.z, 0
449[46d00042_20020042] shl.b r16.z, r16.z, 2
450[42100053_00510053] add.u r20.w, r20.w, r20.y
451[42100066_00640066] add.u r25.z, r25.z, r25.x
452[42100077_00760077] add.u r29.w, r29.w, r29.z
453[42100089_00870089] add.u r34.y, r34.y, r33.w
454[46d000ce_200200cd] l454:
454[46d000ce_200200cd] shl.b r51.z, r51.y, 2
455[421000d0_00ce00cf] add.u r52.x, r51.w, r51.z
456[421000d1_00ce00d6] add.u r52.y, r53.z, r51.z
457[421000d2_00ce00d8] add.u r52.z, r54.x, r51.z
458[421000ce_00ce00cb] add.u r51.z, r50.w, r51.z
459[421000a4_00cd0042] add.u r41.x, r16.z, r51.y
460[421000cd_200100cd] add.u r51.y, r51.y, 1
461[202cc0a1_00000002] mov.u32u32 r40.y, c0.z
462[202cc0a2_00000003] mov.u32u32 r40.z, c0.w
463[204cc0a3_03030303] mov.u32u32 r40.w, 0x3030303
464[46d000a4_200400a4] shl.b r41.x, r41.x, 4
465[46d010ac_200400d0] (ss)shl.b r43.x, r52.x, 4
466[46d009ad_200400d1] (rpt1)shl.b r43.y, (r)r52.y, 4
467[421000a5_200400a4] add.u r41.y, r41.x, 4
468[421000a6_200800a4] add.u r41.z, r41.x, 8
469[421000a7_200c00a4] add.u r41.w, r41.x, 12
470[c00600a8_04e84149] ldg.a.u32 r42.x, g[r40.y+(r41.x<<2)], 4
471[46d000af_200400ce] shl.b r43.w, r51.z, 4
472[c04600b0_04ab0001] ldl.u32 r44.x, l[r43.x], 4
473[429300f9_200400cd] cmps.u.ge p0.y, r51.y, 4
474[c0460023_04ab4001] ldl.u32 r8.w, l[r43.y], 4
475[00000000_00000000] nop
476[c046002d_04ab8001] ldl.u32 r11.y, l[r43.z], 4
477[00000000_00000000] nop
478[c00600b4_04e8414b] ldg.a.u32 r45.x, g[r40.y+(r41.y<<2)], 4
479[00000000_00000000] nop
480[c00600b8_04e8414d] ldg.a.u32 r46.x, g[r40.y+(r41.z<<2)], 4
481[00000000_00000000] nop
482[c00600bc_04e8414f] ldg.a.u32 r47.x, g[r40.y+(r41.w<<2)], 4
483[00000000_00000000] nop
484[c0460036_04abc001] ldl.u32 r13.z, l[r43.w], 4
485[c046003b_04ab0021] ldl.u32 r14.w, l[r43.x+16], 4
486[c0460049_04ab4021] ldl.u32 r18.y, l[r43.y+16], 4
487[c0460054_04ab8021] ldl.u32 r21.x, l[r43.z+16], 4
488[c0460059_04abc021] ldl.u32 r22.y, l[r43.w+16], 4
489[c0460067_04ab0041] ldl.u32 r25.w, l[r43.x+32], 4
490[c0460070_04ab4041] ldl.u32 r28.x, l[r43.y+32], 4
491[c046007c_04ab8041] ldl.u32 r31.x, l[r43.z+32], 4
492[c0460081_04abc041] ldl.u32 r32.y, l[r43.w+32], 4
493[c046008a_04ab0061] ldl.u32 r34.z, l[r43.x+48], 4
494[5390001d_102600b4] (sy)and.b r7.y, r45.x, c9.z
495[645a0421_00a33002] shrm r8.y, 2, r45.x, r40.w
496[43900017_102600a8] and.b r5.w, r42.x, c9.z
497[6454041b_00a33002] shrm r6.w, 2, r42.x, r40.w
498[43900027_102600b8] and.b r9.w, r46.x, c9.z
499[43900031_102600bc] and.b r12.y, r47.x, c9.z
500[6454041c_00a33004] shrm r7.x, 4, r42.x, r40.w
501[645c042b_00a33002] shrm r10.w, 2, r46.x, r40.w
502[645a0422_00a33004] shrm r8.z, 4, r45.x, r40.w
503[645c042c_00a33004] shrm r11.x, 4, r46.x, r40.w
504[668e909f_009f60b0] (ss)dp2acc.mixed.low r39.w, r44.x, r7.y, r39.w
505[200cc002_000000b1] mov.u32u32 r0.z, r44.y
506[668b80a0_00a060b0] dp2acc.mixed.low r40.x, r44.x, r5.w, r40.x
507[668b809c_009c6023] dp2acc.mixed.low r39.x, r8.w, r5.w, r39.x
508[668e809f_409f60b0] dp2acc.mixed.high r39.w, r44.x, r7.y, r39.w
509[6693809e_009e60b0] dp2acc.mixed.low r39.z, r44.x, r9.w, r39.z
510[668b80a0_40a060b0] dp2acc.mixed.high r40.x, r44.x, r5.w, r40.x
511[6693809a_009a6023] dp2acc.mixed.low r38.z, r8.w, r9.w, r38.z
512[6690809f_009f6002] dp2acc.mixed.low r39.w, r0.z, r8.y, r39.w
513[200cc002_000000b1] mov.u32u32 r0.z, r44.y
514[668d80a0_00a060b1] dp2acc.mixed.low r40.x, r44.y, r6.w, r40.x
515[200cc001_000000b2] mov.u32u32 r0.y, r44.z
516[668b809c_409c6023] dp2acc.mixed.high r39.x, r8.w, r5.w, r39.x
517[6690809f_409f6002] dp2acc.mixed.high r39.w, r0.z, r8.y, r39.w
518[200cc002_00000023] mov.u32u32 r0.z, r8.w
519[6693809e_409e60b0] dp2acc.mixed.high r39.z, r44.x, r9.w, r39.z
520[6693809a_409a6023] dp2acc.mixed.high r38.z, r8.w, r9.w, r38.z
521[668d80a0_40a060b1] dp2acc.mixed.high r40.x, r44.y, r6.w, r40.x
522[668e809b_009b6002] dp2acc.mixed.low r38.w, r0.z, r7.y, r38.w
523[200cc002_00000023] mov.u32u32 r0.z, r8.w
524[668d809c_009c6024] dp2acc.mixed.low r39.x, r9.x, r6.w, r39.x
525[6695809e_009e60b1] dp2acc.mixed.low r39.z, r44.y, r10.w, r39.z
526[668e00a0_00a06001] dp2acc.mixed.low r40.x, r0.y, r7.x, r40.x
527[668e809b_409b6002] dp2acc.mixed.high r38.w, r0.z, r7.y, r38.w
528[200cc002_00000023] mov.u32u32 r0.z, r8.w
529[200cc001_000000b2] mov.u32u32 r0.y, r44.z
530[6695809a_009a6024] dp2acc.mixed.low r38.z, r9.x, r10.w, r38.z
531[668d809c_409c6024] dp2acc.mixed.high r39.x, r9.x, r6.w, r39.x
532[66988099_00996002] dp2acc.mixed.low r38.y, r0.z, r12.y, r38.y
533[200cc002_00000023] mov.u32u32 r0.z, r8.w
534[6695809e_409e60b1] dp2acc.mixed.high r39.z, r44.y, r10.w, r39.z
535[668e00a0_40a06001] dp2acc.mixed.high r40.x, r0.y, r7.x, r40.x
536[200cc001_000000b2] mov.u32u32 r0.y, r44.z
537[66988023_40996002] dp2acc.mixed.high r8.w, r0.z, r12.y, r38.y
538[200cc002_0000002d] mov.u32u32 r0.z, r11.y
539[668b8098_0098602d] dp2acc.mixed.low r38.x, r11.y, r5.w, r38.x
540[668b8094_00946036] dp2acc.mixed.low r37.x, r13.z, r5.w, r37.x
541[66938096_0096602d] dp2acc.mixed.low r37.z, r11.y, r9.w, r37.z
542[668e8097_00976002] dp2acc.mixed.low r37.w, r0.z, r7.y, r37.w
543[200cc002_0000002d] mov.u32u32 r0.z, r11.y
544[6691009f_009f60b2] dp2acc.mixed.low r39.w, r44.z, r8.z, r39.w
545[6690809b_009b6024] dp2acc.mixed.low r38.w, r9.x, r8.y, r38.w
546[6695809a_409a6024] dp2acc.mixed.high r38.z, r9.x, r10.w, r38.z
547[66988095_00956002] dp2acc.mixed.low r37.y, r0.z, r12.y, r37.y
548[200cc002_0000002d] mov.u32u32 r0.z, r11.y
549[668e009c_009c6025] dp2acc.mixed.low r39.x, r9.y, r7.x, r39.x
550[6696009e_009e6001] dp2acc.mixed.low r39.z, r0.y, r11.x, r39.z
551[200cc001_000000b2] mov.u32u32 r0.y, r44.z
552[668e8097_40976002] dp2acc.mixed.high r37.w, r0.z, r7.y, r37.w
553[200cc002_0000002d] mov.u32u32 r0.z, r11.y
554[645404a8_00a33006] shrm r42.x, 6, r42.x, r40.w
555[645a04b4_00a33006] shrm r45.x, 6, r45.x, r40.w
556[668b8098_4098602d] dp2acc.mixed.high r38.x, r11.y, r5.w, r38.x
557[66938096_4096602d] dp2acc.mixed.high r37.z, r11.y, r9.w, r37.z
558[6691009f_409f60b2] dp2acc.mixed.high r39.w, r44.z, r8.z, r39.w
559[6690809b_409b6024] dp2acc.mixed.high r38.w, r9.x, r8.y, r38.w
560[6696009a_009a6025] dp2acc.mixed.low r38.z, r9.y, r11.x, r38.z
561[668e009c_409c6025] dp2acc.mixed.high r39.x, r9.y, r7.x, r39.x
562[6696009e_409e6001] dp2acc.mixed.high r39.z, r0.y, r11.x, r39.z
563[668b8017_40946036] dp2acc.mixed.high r5.w, r13.z, r5.w, r37.x
564[6698802d_40956002] dp2acc.mixed.high r11.y, r0.z, r12.y, r37.y
565[200cc001_00000026] mov.u32u32 r0.y, r9.z
566[200cc002_00000037] mov.u32u32 r0.z, r13.w
567[668e8093_00936036] dp2acc.mixed.low r36.w, r13.z, r7.y, r36.w
568[645c04b8_00a33006] shrm r46.x, 6, r46.x, r40.w
569[668d8098_0098602e] dp2acc.mixed.low r38.x, r11.z, r6.w, r38.x
570[66da009f_009f60b3] dp2acc.mixed.low r39.w, r44.w, r45.x, r39.w
571[6691009b_009b6025] dp2acc.mixed.low r38.w, r9.y, r8.z, r38.w
572[6696009a_409a6025] dp2acc.mixed.high r38.z, r9.y, r11.x, r38.z
573[66d4009c_009c6001] dp2acc.mixed.low r39.x, r0.y, r42.x, r39.x
574[668d8017_00176002] dp2acc.mixed.low r5.w, r0.z, r6.w, r5.w
575[200cc001_00000026] mov.u32u32 r0.y, r9.z
576[200cc002_00000037] mov.u32u32 r0.z, r13.w
577[4390001e_102600b5] and.b r7.z, r45.y, c9.z
578[66958096_0096602e] dp2acc.mixed.low r37.z, r11.z, r10.w, r37.z
579[668e801d_40936036] dp2acc.mixed.high r7.y, r13.z, r7.y, r36.w
580[668d8098_4098602e] dp2acc.mixed.high r38.x, r11.z, r6.w, r38.x
581[66da009f_409f60b3] dp2acc.mixed.high r39.w, r44.w, r45.x, r39.w
582[6691009b_409b6025] dp2acc.mixed.high r38.w, r9.y, r8.z, r38.w
583[66dc009a_009a6001] dp2acc.mixed.low r38.z, r0.y, r46.x, r38.z
584[668d801b_40176002] dp2acc.mixed.high r6.w, r0.z, r6.w, r5.w
585[200cc001_00000026] mov.u32u32 r0.y, r9.z
586[200cc002_00000037] mov.u32u32 r0.z, r13.w
587[66938092_00926036] dp2acc.mixed.low r36.z, r13.z, r9.w, r36.z
588[66908097_0097602e] dp2acc.mixed.low r37.w, r11.z, r8.y, r37.w
589[66958096_4096602e] dp2acc.mixed.high r37.z, r11.z, r10.w, r37.z
590[668e0098_0098602f] dp2acc.mixed.low r38.x, r11.w, r7.x, r38.x
591[668f009f_009f603b] dp2acc.mixed.low r39.w, r14.w, r7.z, r39.w
592[66da009b_009b6026] dp2acc.mixed.low r38.w, r9.z, r45.x, r38.w
593[66d4009c_409c6001] dp2acc.mixed.high r39.x, r0.y, r42.x, r39.x
594[6690801d_001d6002] dp2acc.mixed.low r7.y, r0.z, r8.y, r7.y
595[200cc001_00000026] mov.u32u32 r0.y, r9.z
596[200cc002_00000037] mov.u32u32 r0.z, r13.w
597[645a8441_00a33002] shrm r16.y, 2, r45.y, r40.w
598[66938027_40926036] dp2acc.mixed.high r9.w, r13.z, r9.w, r36.z
599[66908097_4097602e] dp2acc.mixed.high r37.w, r11.z, r8.y, r37.w
600[66960096_0096602f] dp2acc.mixed.low r37.z, r11.w, r11.x, r37.z
601[668e0098_4098602f] dp2acc.mixed.high r38.x, r11.w, r7.x, r38.x
602[668f009f_409f603b] dp2acc.mixed.high r39.w, r14.w, r7.z, r39.w
603[66da009b_409b6026] dp2acc.mixed.high r38.w, r9.z, r45.x, r38.w
604[66dc009a_409a6001] dp2acc.mixed.high r38.z, r0.y, r46.x, r38.z
605[66908021_401d6002] dp2acc.mixed.high r8.y, r0.z, r8.y, r7.y
606[200cc001_00000030] mov.u32u32 r0.y, r12.x
607[200cc002_00000037] mov.u32u32 r0.z, r13.w
608[66dc009e_009e60b3] dp2acc.mixed.low r39.z, r44.w, r46.x, r39.z
609[66910097_0097602f] dp2acc.mixed.low r37.w, r11.w, r8.z, r37.w
610[66960096_4096602f] dp2acc.mixed.high r37.z, r11.w, r11.x, r37.z
611[66a0809f_009f603c] dp2acc.mixed.low r39.w, r15.x, r16.y, r39.w
612[668f009b_009b6049] dp2acc.mixed.low r38.w, r18.y, r7.z, r38.w
613[66d40098_00986001] dp2acc.mixed.low r38.x, r0.y, r42.x, r38.x
614[66958027_00276002] dp2acc.mixed.low r9.w, r0.z, r10.w, r9.w
615[200cc001_00000030] mov.u32u32 r0.y, r12.x
616[200cc002_00000037] mov.u32u32 r0.z, r13.w
617[645a8443_00a33004] shrm r16.w, 4, r45.y, r40.w
618[43900028_102600b9] and.b r10.x, r46.y, c9.z
619[66dc009e_409e60b3] dp2acc.mixed.high r39.z, r44.w, r46.x, r39.z
620[66910097_4097602f] dp2acc.mixed.high r37.w, r11.w, r8.z, r37.w
621[66a0809f_409f603c] dp2acc.mixed.high r39.w, r15.x, r16.y, r39.w
622[668f009b_409b6049] dp2acc.mixed.high r38.w, r18.y, r7.z, r38.w
623[66dc0096_00966001] dp2acc.mixed.low r37.z, r0.y, r46.x, r37.z
624[6695802b_40276002] dp2acc.mixed.high r10.w, r0.z, r10.w, r9.w
625[200cc001_00000030] mov.u32u32 r0.y, r12.x
626[200cc002_0000003d] mov.u32u32 r0.z, r15.y
627[66d400a0_00a060b3] dp2acc.mixed.low r40.x, r44.w, r42.x, r40.x
628[6694009e_009e603b] dp2acc.mixed.low r39.z, r14.w, r10.x, r39.z
629[66da0097_00976030] dp2acc.mixed.low r37.w, r12.x, r45.x, r37.w
630[66a0809b_009b604a] dp2acc.mixed.low r38.w, r18.z, r16.y, r38.w
631[66d40098_40986001] dp2acc.mixed.high r38.x, r0.y, r42.x, r38.x
632[66a1809f_009f6002] dp2acc.mixed.low r39.w, r0.z, r16.w, r39.w
633[200cc001_00000030] mov.u32u32 r0.y, r12.x
634[200cc002_0000003d] mov.u32u32 r0.z, r15.y
635[43900018_102600a9] and.b r6.x, r42.y, c9.z
636[645c8444_00a33002] shrm r17.x, 2, r46.y, r40.w
637[645e0435_00a33002] shrm r13.y, 2, r47.x, r40.w
638[66d400a0_40a060b3] dp2acc.mixed.high r40.x, r44.w, r42.x, r40.x
639[6694009e_409e603b] dp2acc.mixed.high r39.z, r14.w, r10.x, r39.z
640[66da0097_40976030] dp2acc.mixed.high r37.w, r12.x, r45.x, r37.w
641[66a0809b_409b604a] dp2acc.mixed.high r38.w, r18.z, r16.y, r38.w
642[66dc0096_40966001] dp2acc.mixed.high r37.z, r0.y, r46.x, r37.z
643[66a1809f_409f6002] dp2acc.mixed.high r39.w, r0.z, r16.w, r39.w
644[200cc001_0000003c] mov.u32u32 r0.y, r15.x
645[200cc002_0000004b] mov.u32u32 r0.z, r18.w
646[66910021_00216038] dp2acc.mixed.low r8.y, r14.x, r8.z, r8.y
647[6694009a_009a6049] dp2acc.mixed.low r38.z, r18.y, r10.x, r38.z
648[669a802d_002d602e] dp2acc.mixed.low r11.y, r11.z, r13.y, r11.y
649[668c00a0_00a0603b] dp2acc.mixed.low r40.x, r14.w, r6.x, r40.x
650[668f0097_00976054] dp2acc.mixed.low r37.w, r21.x, r7.z, r37.w
651[66a2009e_009e6001] dp2acc.mixed.low r39.z, r0.y, r17.x, r39.z
652[66a1809b_009b6002] dp2acc.mixed.low r38.w, r0.z, r16.w, r38.w
653[200cc001_0000003c] mov.u32u32 r0.y, r15.x
654[200cc002_0000004b] mov.u32u32 r0.z, r18.w
655[6454843f_00a33002] shrm r15.w, 2, r42.y, r40.w
656[645e043a_00a33004] shrm r14.z, 4, r47.x, r40.w
657[66910022_40216038] dp2acc.mixed.high r8.z, r14.x, r8.z, r8.y
658[6694009a_409a6049] dp2acc.mixed.high r38.z, r18.y, r10.x, r38.z
659[669a802e_402d602e] dp2acc.mixed.high r11.z, r11.z, r13.y, r11.y
660[668c00a0_40a0603b] dp2acc.mixed.high r40.x, r14.w, r6.x, r40.x
661[668f0097_40976054] dp2acc.mixed.high r37.w, r21.x, r7.z, r37.w
662[66a2009e_409e6001] dp2acc.mixed.high r39.z, r0.y, r17.x, r39.z
663[66a1809b_409b6002] dp2acc.mixed.high r38.w, r0.z, r16.w, r38.w
664[200cc001_0000004a] mov.u32u32 r0.y, r18.z
665[200cc002_00000055] mov.u32u32 r0.z, r21.y
666[66da0022_00226039] dp2acc.mixed.low r8.z, r14.y, r45.x, r8.z
667[669d002e_002e602f] dp2acc.mixed.low r11.z, r11.w, r14.z, r11.z
668[669f80a0_00a0603c] dp2acc.mixed.low r40.x, r15.x, r15.w, r40.x
669[66a2009a_009a6001] dp2acc.mixed.low r38.z, r0.y, r17.x, r38.z
670[66a08097_00976002] dp2acc.mixed.low r37.w, r0.z, r16.y, r37.w
671[200cc001_0000004a] mov.u32u32 r0.y, r18.z
672[200cc002_00000055] mov.u32u32 r0.z, r21.y
673[64548440_00a33004] shrm r16.x, 4, r42.y, r40.w
674[645e04bc_00a33006] shrm r47.x, 6, r47.x, r40.w
675[66da00b4_40226039] dp2acc.mixed.high r45.x, r14.y, r45.x, r8.z
676[669d002f_402e602f] dp2acc.mixed.high r11.w, r11.w, r14.z, r11.z
677[669f80a0_40a0603c] dp2acc.mixed.high r40.x, r15.x, r15.w, r40.x
678[66a2009a_409a6001] dp2acc.mixed.high r38.z, r0.y, r17.x, r38.z
679[66a08097_40976002] dp2acc.mixed.high r37.w, r0.z, r16.y, r37.w
680[200cc001_00000054] mov.u32u32 r0.y, r21.x
681[645c844d_00a33004] shrm r19.y, 4, r46.y, r40.w
682[6698809d_009d60b0] dp2acc.mixed.low r39.y, r44.x, r12.y, r39.y
683[668e001b_001b6038] dp2acc.mixed.low r6.w, r14.x, r7.x, r6.w
684[668f00b4_00b46059] dp2acc.mixed.low r45.x, r22.y, r7.z, r45.x
685[66de002f_002f6030] dp2acc.mixed.low r11.w, r12.x, r47.x, r11.w
686[66a000a0_00a0603d] dp2acc.mixed.low r40.x, r15.y, r16.x, r40.x
687[66a18097_00976056] dp2acc.mixed.low r37.w, r21.z, r16.w, r37.w
688[668c0098_00986001] dp2acc.mixed.low r38.x, r0.y, r6.x, r38.x
689[200cc001_00000054] mov.u32u32 r0.y, r21.x
690[43900032_102600bd] and.b r12.z, r47.y, c9.z
691[645a84b5_00a33006] shrm r45.y, 6, r45.y, r40.w
692[645484a9_00a33006] shrm r42.y, 6, r42.y, r40.w
693[200cc002_00000057] mov.u32u32 r0.z, r21.w
694[66a6809e_009e603d] dp2acc.mixed.low r39.z, r15.y, r19.y, r39.z
695[669880b0_409d60b0] dp2acc.mixed.high r44.x, r44.x, r12.y, r39.y
696[668e001c_401b6038] dp2acc.mixed.high r7.x, r14.x, r7.x, r6.w
697[668f001e_40b46059] dp2acc.mixed.high r7.z, r22.y, r7.z, r45.x
698[66de0030_402f6030] dp2acc.mixed.high r12.x, r12.x, r47.x, r11.w
699[66a000a0_40a0603d] dp2acc.mixed.high r40.x, r15.y, r16.x, r40.x
700[66a18097_40976056] dp2acc.mixed.high r37.w, r21.z, r16.w, r37.w
701[66940096_00966001] dp2acc.mixed.low r37.z, r0.y, r10.x, r37.z
702[200cc001_00000054] mov.u32u32 r0.y, r21.x
703[6696002b_002b6038] dp2acc.mixed.low r10.w, r14.x, r11.x, r10.w
704[668c009c_009c6049] dp2acc.mixed.low r39.x, r18.y, r6.x, r39.x
705[645c84b9_00a33006] shrm r46.y, 6, r46.y, r40.w
706[66a6809e_409e603d] dp2acc.mixed.high r39.z, r15.y, r19.y, r39.z
707[669a80b0_00b060b1] dp2acc.mixed.low r44.x, r44.y, r13.y, r44.x
708[66d4001c_001c6039] dp2acc.mixed.low r7.x, r14.y, r42.x, r7.x
709[66a0801e_001e605a] dp2acc.mixed.low r7.z, r22.z, r16.y, r7.z
710[66d480a0_00a0603e] dp2acc.mixed.low r40.x, r15.z, r42.y, r40.x
711[66da8097_00976002] dp2acc.mixed.low r37.w, r0.z, r45.y, r37.w
712[66990030_00306001] dp2acc.mixed.low r12.x, r0.y, r12.z, r12.x
713[200cc002_00000057] mov.u32u32 r0.z, r21.w
714[200cc001_00000054] mov.u32u32 r0.y, r21.x
715[43900019_102600aa] and.b r6.y, r42.z, c9.z
716[6696002c_402b6038] dp2acc.mixed.high r11.x, r14.x, r11.x, r10.w
717[668c009c_409c6049] dp2acc.mixed.high r39.x, r18.y, r6.x, r39.x
718[66dc809e_009e603e] dp2acc.mixed.low r39.z, r15.z, r46.y, r39.z
719[669a80b1_40b060b1] dp2acc.mixed.high r44.y, r44.y, r13.y, r44.x
720[66d400a8_401c6039] dp2acc.mixed.high r42.x, r14.y, r42.x, r7.x
721[66a08041_401e605a] dp2acc.mixed.high r16.y, r22.z, r16.y, r7.z
722[66d480a0_40a0603e] dp2acc.mixed.high r40.x, r15.z, r42.y, r40.x
723[66da8097_40976002] dp2acc.mixed.high r37.w, r0.z, r45.y, r37.w
724[668c0098_40986001] dp2acc.mixed.high r38.x, r0.y, r6.x, r38.x
725[200cc002_0000005b] mov.u32u32 r0.z, r22.w
726[200cc001_00000054] mov.u32u32 r0.y, r21.x
727[43900029_102600ba] and.b r10.y, r46.z, c9.z
728[66da809f_009f603e] dp2acc.mixed.low r39.w, r15.z, r45.y, r39.w
729[66da809b_009b604c] dp2acc.mixed.low r38.w, r19.x, r45.y, r38.w
730[66dc002c_002c6039] dp2acc.mixed.low r11.x, r14.y, r46.x, r11.x
731[669f809c_009c604a] dp2acc.mixed.low r39.x, r18.z, r15.w, r39.x
732[66dc809e_409e603e] dp2acc.mixed.high r39.z, r15.z, r46.y, r39.z
733[669d00b1_00b160b2] dp2acc.mixed.low r44.y, r44.z, r14.z, r44.y
734[668c00a8_00a86059] dp2acc.mixed.low r42.x, r22.y, r6.x, r42.x
735[668c80a0_00a06067] dp2acc.mixed.low r40.x, r25.w, r6.y, r40.x
736[669f8098_00986055] dp2acc.mixed.low r38.x, r21.y, r15.w, r38.x
737[66a18041_00416002] dp2acc.mixed.low r16.y, r0.z, r16.w, r16.y
738[66940096_40966001] dp2acc.mixed.high r37.z, r0.y, r10.x, r37.z
739[200cc002_0000005b] mov.u32u32 r0.z, r22.w
740[200cc001_00000054] mov.u32u32 r0.y, r21.x
741[6455045d_00a33002] shrm r23.y, 2, r42.z, r40.w
742[4390001f_102600b6] and.b r7.w, r45.z, c9.z
743[66da809f_409f603e] dp2acc.mixed.high r39.w, r15.z, r45.y, r39.w
744[66da809b_409b604c] dp2acc.mixed.high r38.w, r19.x, r45.y, r38.w
745[66dc00b8_402c6039] dp2acc.mixed.high r46.x, r14.y, r46.x, r11.x
746[669f809c_409c604a] dp2acc.mixed.high r39.x, r18.z, r15.w, r39.x
747[6694809e_009e6067] dp2acc.mixed.low r39.z, r25.w, r10.y, r39.z
748[669d00b2_40b160b2] dp2acc.mixed.high r44.z, r44.z, r14.z, r44.y
749[668c0018_40a86059] dp2acc.mixed.high r6.x, r22.y, r6.x, r42.x
750[668c80a0_40a06067] dp2acc.mixed.high r40.x, r25.w, r6.y, r40.x
751[669f8098_40986055] dp2acc.mixed.high r38.x, r21.y, r15.w, r38.x
752[66a18043_40416002] dp2acc.mixed.high r16.w, r0.z, r16.w, r16.y
753[66990054_40306001] dp2acc.mixed.high r21.x, r0.y, r12.z, r12.x
754[200cc002_00000067] mov.u32u32 r0.z, r25.w
755[200cc001_00000056] mov.u32u32 r0.y, r21.z
756[645d0461_00a33002] shrm r24.y, 2, r46.z, r40.w
757[668f809b_009b6070] dp2acc.mixed.low r38.w, r28.x, r7.w, r38.w
758[669400b8_00b86059] dp2acc.mixed.low r46.x, r22.y, r10.x, r46.x
759[66a0009c_009c604b] dp2acc.mixed.low r39.x, r18.w, r16.x, r39.x
760[6694809e_409e6067] dp2acc.mixed.high r39.z, r25.w, r10.y, r39.z
761[66de00b2_00b260b3] dp2acc.mixed.low r44.z, r44.w, r47.x, r44.z
762[669f8018_0018605a] dp2acc.mixed.low r6.x, r22.z, r15.w, r6.x
763[66ae80a0_00a06068] dp2acc.mixed.low r40.x, r26.x, r23.y, r40.x
764[668f809f_009f6002] dp2acc.mixed.low r39.w, r0.z, r7.w, r39.w
765[66a00098_00986001] dp2acc.mixed.low r38.x, r0.y, r16.x, r38.x
766[200cc002_00000067] mov.u32u32 r0.z, r25.w
767[200cc001_00000056] mov.u32u32 r0.y, r21.z
768[6455045e_00a33004] shrm r23.z, 4, r42.z, r40.w
769[645b045f_00a33002] shrm r23.w, 2, r45.z, r40.w
770[668f809b_409b6070] dp2acc.mixed.high r38.w, r28.x, r7.w, r38.w
771[66940028_40b86059] dp2acc.mixed.high r10.x, r22.y, r10.x, r46.x
772[66a0009c_409c604b] dp2acc.mixed.high r39.x, r18.w, r16.x, r39.x
773[66b0809e_009e6068] dp2acc.mixed.low r39.z, r26.x, r24.y, r39.z
774[66de00b3_40b260b3] dp2acc.mixed.high r44.w, r44.w, r47.x, r44.z
775[669f803f_4018605a] dp2acc.mixed.high r15.w, r22.z, r15.w, r6.x
776[66ae80a0_40a06068] dp2acc.mixed.high r40.x, r26.x, r23.y, r40.x
777[668f809f_409f6002] dp2acc.mixed.high r39.w, r0.z, r7.w, r39.w
778[66a00098_40986001] dp2acc.mixed.high r38.x, r0.y, r16.x, r38.x
779[200cc002_00000071] mov.u32u32 r0.z, r28.y
780[200cc001_0000005a] mov.u32u32 r0.y, r22.z
781[645d046b_00a33004] shrm r26.w, 4, r46.z, r40.w
782[66a20096_00966055] dp2acc.mixed.low r37.z, r21.y, r17.x, r37.z
783[668f8097_0097607c] dp2acc.mixed.low r37.w, r31.x, r7.w, r37.w
784[66d4809c_009c604c] dp2acc.mixed.low r39.x, r19.x, r42.y, r39.x
785[66b0809e_409e6068] dp2acc.mixed.high r39.z, r26.x, r24.y, r39.z
786[669900b3_00b3603b] dp2acc.mixed.low r44.w, r14.w, r12.z, r44.w
787[66a0003f_003f605b] dp2acc.mixed.low r15.w, r22.w, r16.x, r15.w
788[66af00a0_00a06069] dp2acc.mixed.low r40.x, r26.y, r23.z, r40.x
789[66af809b_009b6002] dp2acc.mixed.low r38.w, r0.z, r23.w, r38.w
790[66a20028_00286001] dp2acc.mixed.low r10.x, r0.y, r17.x, r10.x
791[200cc002_00000071] mov.u32u32 r0.z, r28.y
792[200cc001_0000005a] mov.u32u32 r0.y, r22.z
793[645e844e_00a33002] shrm r19.z, 2, r47.y, r40.w
794[645504aa_00a33006] shrm r42.z, 6, r42.z, r40.w
795[66a20096_40966055] dp2acc.mixed.high r37.z, r21.y, r17.x, r37.z
796[668f8097_4097607c] dp2acc.mixed.high r37.w, r31.x, r7.w, r37.w
797[66d4809c_409c604c] dp2acc.mixed.high r39.x, r19.x, r42.y, r39.x
798[66b5809e_009e6069] dp2acc.mixed.low r39.z, r26.y, r26.w, r39.z
799[6699003b_40b3603b] dp2acc.mixed.high r14.w, r14.w, r12.z, r44.w
800[66a00040_403f605b] dp2acc.mixed.high r16.x, r22.w, r16.x, r15.w
801[66af00a0_40a06069] dp2acc.mixed.high r40.x, r26.y, r23.z, r40.x
802[66af809b_409b6002] dp2acc.mixed.high r38.w, r0.z, r23.w, r38.w
803[66a20044_40286001] dp2acc.mixed.high r17.x, r0.y, r17.x, r10.x
804[200cc002_0000007d] mov.u32u32 r0.z, r31.y
805[200cc001_0000006a] mov.u32u32 r0.y, r26.z
806[66d48098_00986057] dp2acc.mixed.low r38.x, r21.w, r42.y, r38.x
807[645d04ba_00a33006] shrm r46.z, 6, r46.z, r40.w
808[668c809c_009c6070] dp2acc.mixed.low r39.x, r28.x, r6.y, r39.x
809[66b5809e_409e6069] dp2acc.mixed.high r39.z, r26.y, r26.w, r39.z
810[66a7003b_003b603c] dp2acc.mixed.low r14.w, r15.x, r19.z, r14.w
811[66d48040_0040605c] dp2acc.mixed.low r16.x, r23.x, r42.y, r16.x
812[66af8097_00976002] dp2acc.mixed.low r37.w, r0.z, r23.w, r37.w
813[66d500a0_00a06001] dp2acc.mixed.low r40.x, r0.y, r42.z, r40.x
814[200cc002_0000007d] mov.u32u32 r0.z, r31.y
815[200cc001_0000006a] mov.u32u32 r0.y, r26.z
816[645e8458_00a33004] shrm r22.x, 4, r47.y, r40.w
817[66d48098_40986057] dp2acc.mixed.high r38.x, r21.w, r42.y, r38.x
818[668c809c_409c6070] dp2acc.mixed.high r39.x, r28.x, r6.y, r39.x
819[66a7003c_403b603c] dp2acc.mixed.high r15.x, r15.x, r19.z, r14.w
820[66af8097_40976002] dp2acc.mixed.high r37.w, r0.z, r23.w, r37.w
821[66dd009e_009e6001] dp2acc.mixed.low r39.z, r0.y, r46.z, r39.z
822[66d480a9_4040605c] dp2acc.mixed.high r42.y, r23.x, r42.y, r16.x
823[200cc002_00000081] mov.u32u32 r0.z, r32.y
824[200cc001_0000006a] mov.u32u32 r0.y, r26.z
825[66da8043_0043605c] dp2acc.mixed.low r16.w, r23.x, r45.y, r16.w
826[668c8098_0098607c] dp2acc.mixed.low r38.x, r31.x, r6.y, r38.x
827[66ae809c_009c6071] dp2acc.mixed.low r39.x, r28.y, r23.y, r39.x
828[66ac003c_003c603d] dp2acc.mixed.low r15.x, r15.y, r22.x, r15.x
829[668c80a9_00a96002] dp2acc.mixed.low r42.y, r0.z, r6.y, r42.y
830[66d500a0_40a06001] dp2acc.mixed.high r40.x, r0.y, r42.z, r40.x
831[200cc002_00000081] mov.u32u32 r0.z, r32.y
832[200cc001_0000006a] mov.u32u32 r0.y, r26.z
833[645e84bd_00a33006] shrm r47.y, 6, r47.y, r40.w
834[66da80b5_4043605c] dp2acc.mixed.high r45.y, r23.x, r45.y, r16.w
835[668c8098_4098607c] dp2acc.mixed.high r38.x, r31.x, r6.y, r38.x
836[66ae809c_409c6071] dp2acc.mixed.high r39.x, r28.y, r23.y, r39.x
837[66ac003d_403c603d] dp2acc.mixed.high r15.y, r15.y, r22.x, r15.x
838[66dd009e_409e6001] dp2acc.mixed.high r39.z, r0.y, r46.z, r39.z
839[668c8019_40a96002] dp2acc.mixed.high r6.y, r0.z, r6.y, r42.y
840[200cc001_00000072] mov.u32u32 r0.y, r28.z
841[200cc002_00000081] mov.u32u32 r0.z, r32.y
842[66ae8098_0098607d] dp2acc.mixed.low r38.x, r31.y, r23.y, r38.x
843[66de803d_003d603e] dp2acc.mixed.low r15.y, r15.z, r47.y, r15.y
844[66ae8019_00196082] dp2acc.mixed.low r6.y, r32.z, r23.y, r6.y
845[66af009c_009c6001] dp2acc.mixed.low r39.x, r0.y, r23.z, r39.x
846[668f80b5_00b56002] dp2acc.mixed.low r45.y, r0.z, r7.w, r45.y
847[200cc001_00000072] mov.u32u32 r0.y, r28.z
848[200cc002_00000081] mov.u32u32 r0.z, r32.y
849[43900033_102600be] and.b r12.w, r47.z, c9.z
850[66ae8098_4098607d] dp2acc.mixed.high r38.x, r31.y, r23.y, r38.x
851[66de803e_403d603e] dp2acc.mixed.high r15.z, r15.z, r47.y, r15.y
852[66af009c_409c6001] dp2acc.mixed.high r39.x, r0.y, r23.z, r39.x
853[668f801f_40b56002] dp2acc.mixed.high r7.w, r0.z, r7.w, r45.y
854[66ae805d_40196082] dp2acc.mixed.high r23.y, r32.z, r23.y, r6.y
855[200cc001_0000007e] mov.u32u32 r0.y, r31.z
856[66af809f_009f6068] dp2acc.mixed.low r39.w, r26.x, r23.w, r39.w
857[6699803e_003e6067] dp2acc.mixed.low r15.z, r25.w, r12.w, r15.z
858[66af801f_001f6082] dp2acc.mixed.low r7.w, r32.z, r23.w, r7.w
859[66af005d_005d6083] dp2acc.mixed.low r23.y, r32.w, r23.z, r23.y
860[66af0098_00986001] dp2acc.mixed.low r38.x, r0.y, r23.z, r38.x
861[200cc001_0000007e] mov.u32u32 r0.y, r31.z
862[645b0460_00a33004] shrm r24.x, 4, r45.z, r40.w
863[645f046c_00a33002] shrm r27.x, 2, r47.z, r40.w
864[66af809f_409f6068] dp2acc.mixed.high r39.w, r26.x, r23.w, r39.w
865[66998067_403e6067] dp2acc.mixed.high r25.w, r25.w, r12.w, r15.z
866[66af0098_40986001] dp2acc.mixed.high r38.x, r0.y, r23.z, r38.x
867[66af805f_401f6082] dp2acc.mixed.high r23.w, r32.z, r23.w, r7.w
868[200cc001_00000084] mov.u32u32 r0.y, r33.x
869[66af005e_405d6083] dp2acc.mixed.high r23.z, r32.w, r23.z, r23.y
870[66d5009c_009c6073] dp2acc.mixed.low r39.x, r28.w, r42.z, r39.x
871[66b0009b_009b6072] dp2acc.mixed.low r38.w, r28.z, r24.x, r38.w
872[66b00097_0097607e] dp2acc.mixed.low r37.w, r31.z, r24.x, r37.w
873[66b0009f_009f6069] dp2acc.mixed.low r39.w, r26.y, r24.x, r39.w
874[66b60067_00676068] dp2acc.mixed.low r25.w, r26.x, r27.x, r25.w
875[66d50098_0098607f] dp2acc.mixed.low r38.x, r31.w, r42.z, r38.x
876[66b0005f_005f6083] dp2acc.mixed.low r23.w, r32.w, r24.x, r23.w
877[66d5005e_005e6001] dp2acc.mixed.low r23.z, r0.y, r42.z, r23.z
878[200cc001_00000084] mov.u32u32 r0.y, r33.x
879[645f046d_00a33004] shrm r27.y, 4, r47.z, r40.w
880[645b04b6_00a33006] shrm r45.z, 6, r45.z, r40.w
881[66d5009c_409c6073] dp2acc.mixed.high r39.x, r28.w, r42.z, r39.x
882[66b0009b_409b6072] dp2acc.mixed.high r38.w, r28.z, r24.x, r38.w
883[66b00097_4097607e] dp2acc.mixed.high r37.w, r31.z, r24.x, r37.w
884[66b0009f_409f6069] dp2acc.mixed.high r39.w, r26.y, r24.x, r39.w
885[66b60068_40676068] dp2acc.mixed.high r26.x, r26.x, r27.x, r25.w
886[66d50098_4098607f] dp2acc.mixed.high r38.x, r31.w, r42.z, r38.x
887[66b00060_405f6083] dp2acc.mixed.high r24.x, r32.w, r24.x, r23.w
888[66d500aa_405e6001] dp2acc.mixed.high r42.z, r0.y, r42.z, r23.z
889[200cc001_00000084] mov.u32u32 r0.y, r33.x
890[66a6809a_009a604b] dp2acc.mixed.low r38.z, r18.w, r19.y, r38.z
891[66db009b_009b6073] dp2acc.mixed.low r38.w, r28.w, r45.z, r38.w
892[66db0097_0097607f] dp2acc.mixed.low r37.w, r31.w, r45.z, r37.w
893[66db009f_009f606a] dp2acc.mixed.low r39.w, r26.z, r45.z, r39.w
894[66b68068_00686069] dp2acc.mixed.low r26.x, r26.y, r27.y, r26.x
895[66db0060_00606001] dp2acc.mixed.low r24.x, r0.y, r45.z, r24.x
896[200cc001_00000084] mov.u32u32 r0.y, r33.x
897[4390001a_102600ab] and.b r6.z, r42.w, c9.z
898[645f04be_00a33006] shrm r47.z, 6, r47.z, r40.w
899[66a6809a_409a604b] dp2acc.mixed.high r38.z, r18.w, r19.y, r38.z
900[66db009b_409b6073] dp2acc.mixed.high r38.w, r28.w, r45.z, r38.w
901[66db0097_4097607f] dp2acc.mixed.high r37.w, r31.w, r45.z, r37.w
902[66db009f_409f606a] dp2acc.mixed.high r39.w, r26.z, r45.z, r39.w
903[66b68069_40686069] dp2acc.mixed.high r26.y, r26.y, r27.y, r26.x
904[66db00b6_40606001] dp2acc.mixed.high r45.z, r0.y, r45.z, r24.x
905[200cc001_0000008a] mov.u32u32 r0.y, r34.z
906[4390002a_102600bb] and.b r10.z, r46.w, c9.z
907[66dc809a_009a604c] dp2acc.mixed.low r38.z, r19.x, r46.y, r38.z
908[66df0069_0069606a] dp2acc.mixed.low r26.y, r26.z, r47.z, r26.y
909[668d00a0_00a06001] dp2acc.mixed.low r40.x, r0.y, r6.z, r40.x
910[200cc001_0000008a] mov.u32u32 r0.y, r34.z
911[43900034_102600bf] and.b r13.x, r47.w, c9.z
912[66dc809a_409a604c] dp2acc.mixed.high r38.z, r19.x, r46.y, r38.z
913[66df006a_4069606a] dp2acc.mixed.high r26.z, r26.z, r47.z, r26.y
914[6695009e_009e6001] dp2acc.mixed.low r39.z, r0.y, r10.z, r39.z
915[200cc001_0000008a] mov.u32u32 r0.y, r34.z
916[6694809a_009a6070] dp2acc.mixed.low r38.z, r28.x, r10.y, r38.z
917[66988091_00916036] dp2acc.mixed.low r36.y, r13.z, r12.y, r36.y
918[43900020_102600b7] and.b r8.x, r45.w, c9.z
919[669a006a_006a6001] dp2acc.mixed.low r26.z, r0.y, r13.x, r26.z
920[200cc001_0000008a] mov.u32u32 r0.y, r34.z
921[6694809a_409a6070] dp2acc.mixed.high r38.z, r28.x, r10.y, r38.z
922[645d8476_00a33002] shrm r29.z, 2, r46.w, r40.w
923[66988036_40916036] dp2acc.mixed.high r13.z, r13.z, r12.y, r36.y
924[c046008e_04ab4061] ldl.u32 r35.z, l[r43.y+48], 4
925[c0460092_04ab8061] ldl.u32 r36.z, l[r43.z+48], 4
926[668d00a0_40a06001] dp2acc.mixed.high r40.x, r0.y, r6.z, r40.x
927[200cc001_0000008a] mov.u32u32 r0.y, r34.z
928[66b0809a_009a6071] dp2acc.mixed.low r38.z, r28.y, r24.y, r38.z
929[669a8023_00236024] dp2acc.mixed.low r8.w, r9.x, r13.y, r8.w
930[6690009f_009f608a] dp2acc.mixed.low r39.w, r34.z, r8.x, r39.w
931[6695009e_409e6001] dp2acc.mixed.high r39.z, r0.y, r10.z, r39.z
932[669a8036_00366037] dp2acc.mixed.low r13.z, r13.w, r13.y, r13.z
933[66b0809a_409a6071] dp2acc.mixed.high r38.z, r28.y, r24.y, r38.z
934[200cc001_0000008a] mov.u32u32 r0.y, r34.z
935[66bb009e_009e608b] dp2acc.mixed.low r39.z, r34.w, r29.z, r39.z
936[645d8478_00a33004] shrm r30.x, 4, r46.w, r40.w
937[66a68096_00966056] dp2acc.mixed.low r37.z, r21.z, r19.y, r37.z
938[669a8024_40236024] dp2acc.mixed.high r9.x, r9.x, r13.y, r8.w
939[6690009f_409f608a] dp2acc.mixed.high r39.w, r34.z, r8.x, r39.w
940[669a8037_40366037] dp2acc.mixed.high r13.w, r13.w, r13.y, r13.z
941[66b5809a_009a6072] dp2acc.mixed.low r38.z, r28.z, r26.w, r38.z
942[66bb009e_409e608b] dp2acc.mixed.high r39.z, r34.w, r29.z, r39.z
943[669a008a_406a6001] dp2acc.mixed.high r34.z, r0.y, r13.x, r26.z
944[200cc001_0000008c] mov.u32u32 r0.y, r35.x
945[66a68096_40966056] dp2acc.mixed.high r37.z, r21.z, r19.y, r37.z
946[669d0024_00246025] dp2acc.mixed.low r9.x, r9.y, r14.z, r9.x
947[669d0037_00376038] dp2acc.mixed.low r13.w, r14.x, r14.z, r13.w
948[66b5809a_409a6072] dp2acc.mixed.high r38.z, r28.z, r26.w, r38.z
949[66bc009e_009e6001] dp2acc.mixed.low r39.z, r0.y, r30.x, r39.z
950[200cc001_0000008c] mov.u32u32 r0.y, r35.x
951[66dc8096_00966057] dp2acc.mixed.low r37.z, r21.w, r46.y, r37.z
952[669d0025_40246025] dp2acc.mixed.high r9.y, r9.y, r14.z, r9.x
953[669d0038_40376038] dp2acc.mixed.high r14.x, r14.x, r14.z, r13.w
954[66dd009a_009a6073] dp2acc.mixed.low r38.z, r28.w, r46.z, r38.z
955[66bc009e_409e6001] dp2acc.mixed.high r39.z, r0.y, r30.x, r39.z
956[200cd001_0000008e] (ss)mov.u32u32 r0.y, r35.z
957[66dc8096_40966057] dp2acc.mixed.high r37.z, r21.w, r46.y, r37.z
958[66de0025_00256026] dp2acc.mixed.low r9.y, r9.z, r47.x, r9.y
959[66de0038_00386039] dp2acc.mixed.low r14.x, r14.y, r47.x, r14.x
960[66dd009a_409a6073] dp2acc.mixed.high r38.z, r28.w, r46.z, r38.z
961[668d009c_009c6001] dp2acc.mixed.low r39.x, r0.y, r6.z, r39.x
962[200cc001_0000008e] mov.u32u32 r0.y, r35.z
963[66948096_0096607c] dp2acc.mixed.low r37.z, r31.x, r10.y, r37.z
964[66de0026_40256026] dp2acc.mixed.high r9.z, r9.z, r47.x, r9.y
965[66de0039_40386039] dp2acc.mixed.high r14.y, r14.y, r47.x, r14.x
966[6695009a_009a6001] dp2acc.mixed.low r38.z, r0.y, r10.z, r38.z
967[200cc001_0000008e] mov.u32u32 r0.y, r35.z
968[66948096_4096607c] dp2acc.mixed.high r37.z, r31.x, r10.y, r37.z
969[66990026_00266049] dp2acc.mixed.low r9.z, r18.y, r12.z, r9.z
970[66990039_00396059] dp2acc.mixed.low r14.y, r22.y, r12.z, r14.y
971[668d009c_409c6001] dp2acc.mixed.high r39.x, r0.y, r6.z, r39.x
972[200cc001_0000008e] mov.u32u32 r0.y, r35.z
973[66b08096_0096607d] dp2acc.mixed.low r37.z, r31.y, r24.y, r37.z
974[66990049_40266049] dp2acc.mixed.high r18.y, r18.y, r12.z, r9.z
975[66990059_40396059] dp2acc.mixed.high r22.y, r22.y, r12.z, r14.y
976[6695009a_409a6001] dp2acc.mixed.high r38.z, r0.y, r10.z, r38.z
977[66a70054_00546055] dp2acc.mixed.low r21.x, r21.y, r19.z, r21.x
978[66b08096_4096607d] dp2acc.mixed.high r37.z, r31.y, r24.y, r37.z
979[66a70049_0049604a] dp2acc.mixed.low r18.y, r18.z, r19.z, r18.y
980[66a70059_0059605a] dp2acc.mixed.low r22.y, r22.z, r19.z, r22.y
981[66bb009a_009a608f] dp2acc.mixed.low r38.z, r35.w, r29.z, r38.z
982[200cc001_00000090] mov.u32u32 r0.y, r36.x
983[66a70055_40546055] dp2acc.mixed.high r21.y, r21.y, r19.z, r21.x
984[66b58096_0096607e] dp2acc.mixed.low r37.z, r31.z, r26.w, r37.z
985[66a7004a_4049604a] dp2acc.mixed.high r18.z, r18.z, r19.z, r18.y
986[66a7005a_4059605a] dp2acc.mixed.high r22.z, r22.z, r19.z, r22.y
987[66bb009a_409a608f] dp2acc.mixed.high r38.z, r35.w, r29.z, r38.z
988[66a68044_0044605b] dp2acc.mixed.low r17.x, r22.w, r19.y, r17.x
989[66ac0055_00556056] dp2acc.mixed.low r21.y, r21.z, r22.x, r21.y
990[66b58096_4096607e] dp2acc.mixed.high r37.z, r31.z, r26.w, r37.z
991[66ac004a_004a604b] dp2acc.mixed.low r18.z, r18.w, r22.x, r18.z
992[66ac005a_005a605b] dp2acc.mixed.low r22.z, r22.w, r22.x, r22.z
993[66bc009a_009a6001] dp2acc.mixed.low r38.z, r0.y, r30.x, r38.z
994[200cc001_00000090] mov.u32u32 r0.y, r36.x
995[66a6804d_4044605b] dp2acc.mixed.high r19.y, r22.w, r19.y, r17.x
996[66ac0056_40556056] dp2acc.mixed.high r21.z, r21.z, r22.x, r21.y
997[66dd0096_0096607f] dp2acc.mixed.low r37.z, r31.w, r46.z, r37.z
998[66ac004b_404a604b] dp2acc.mixed.high r18.w, r18.w, r22.x, r18.z
999[66bc009a_409a6001] dp2acc.mixed.high r38.z, r0.y, r30.x, r38.z
1000[66ac005b_405a605b] dp2acc.mixed.high r22.w, r22.w, r22.x, r22.z
1001[200cc001_00000092] mov.u32u32 r0.y, r36.z
1002[66dc804d_004d605c] dp2acc.mixed.low r19.y, r23.x, r46.y, r19.y
1003[66de8056_00566057] dp2acc.mixed.low r21.z, r21.w, r47.y, r21.z
1004[66dd0096_4096607f] dp2acc.mixed.high r37.z, r31.w, r46.z, r37.z
1005[66de804b_004b604c] dp2acc.mixed.low r18.w, r19.x, r47.y, r18.w
1006[66de805b_005b605c] dp2acc.mixed.low r22.w, r23.x, r47.y, r22.w
1007[668d0098_00986001] dp2acc.mixed.low r38.x, r0.y, r6.z, r38.x
1008[200cc001_00000092] mov.u32u32 r0.y, r36.z
1009[200cc002_00000081] mov.u32u32 r0.z, r32.y
1010[66dc80b9_404d605c] dp2acc.mixed.high r46.y, r23.x, r46.y, r19.y
1011[66de8057_40566057] dp2acc.mixed.high r21.w, r21.w, r47.y, r21.z
1012[66de804c_404b604c] dp2acc.mixed.high r19.x, r19.x, r47.y, r18.w
1013[66950096_00966001] dp2acc.mixed.low r37.z, r0.y, r10.z, r37.z
1014[66de805c_405b605c] dp2acc.mixed.high r23.x, r23.x, r47.y, r22.w
1015[200cc001_00000092] mov.u32u32 r0.y, r36.z
1016[669480b9_00b96002] dp2acc.mixed.low r46.y, r0.z, r10.y, r46.y
1017[66998057_0057607c] dp2acc.mixed.low r21.w, r31.x, r12.w, r21.w
1018[6699804c_004c6070] dp2acc.mixed.low r19.x, r28.x, r12.w, r19.x
1019[6699805c_005c6081] dp2acc.mixed.low r23.x, r32.y, r12.w, r23.x
1020[668d0098_40986001] dp2acc.mixed.high r38.x, r0.y, r6.z, r38.x
1021[200cc002_00000081] mov.u32u32 r0.z, r32.y
1022[200cc001_00000092] mov.u32u32 r0.y, r36.z
1023[6455846e_00a33002] shrm r27.z, 2, r42.w, r40.w
1024[6455846f_00a33004] shrm r27.w, 4, r42.w, r40.w
1025[645b8474_00a33002] shrm r29.x, 2, r45.w, r40.w
1026[645b8475_00a33004] shrm r29.y, 4, r45.w, r40.w
1027[645f8479_00a33002] shrm r30.y, 2, r47.w, r40.w
1028[645f8480_00a33004] shrm r32.x, 4, r47.w, r40.w
1029[645d84bb_00a33006] shrm r46.w, 6, r46.w, r40.w
1030[645584ab_00a33006] shrm r42.w, 6, r42.w, r40.w
1031[645b84b7_00a33006] shrm r45.w, 6, r45.w, r40.w
1032[645f84bf_00a33006] shrm r47.w, 6, r47.w, r40.w
1033[c04600a1_04abc061] ldl.u32 r40.y, l[r43.w+48], 4
1034[6699807c_4057607c] dp2acc.mixed.high r31.x, r31.x, r12.w, r21.w
1035[66998070_404c6070] dp2acc.mixed.high r28.x, r28.x, r12.w, r19.x
1036[66948029_40b96002] dp2acc.mixed.high r10.y, r0.z, r10.y, r46.y
1037[66998081_405c6081] dp2acc.mixed.high r32.y, r32.y, r12.w, r23.x
1038[66950096_40966001] dp2acc.mixed.high r37.z, r0.y, r10.z, r37.z
1039[66b6007c_007c607d] dp2acc.mixed.low r31.x, r31.y, r27.x, r31.x
1040[66b60070_00706071] dp2acc.mixed.low r28.x, r28.y, r27.x, r28.x
1041[66b08029_00296082] dp2acc.mixed.low r10.y, r32.z, r24.y, r10.y
1042[66b60081_00816082] dp2acc.mixed.low r32.y, r32.z, r27.x, r32.y
1043[66bb0096_00966093] dp2acc.mixed.low r37.z, r36.w, r29.z, r37.z
1044[200cc002_00000083] mov.u32u32 r0.z, r32.w
1045[200cc001_00000094] mov.u32u32 r0.y, r37.x
1046[66b6007d_407c607d] dp2acc.mixed.high r31.y, r31.y, r27.x, r31.x
1047[66b60071_40706071] dp2acc.mixed.high r28.y, r28.y, r27.x, r28.x
1048[66b08061_40296082] dp2acc.mixed.high r24.y, r32.z, r24.y, r10.y
1049[66bb0096_40966093] dp2acc.mixed.high r37.z, r36.w, r29.z, r37.z
1050[66b60082_40816082] dp2acc.mixed.high r32.z, r32.z, r27.x, r32.y
1051[668d10aa_00aa60a1] (ss)dp2acc.mixed.low r42.z, r40.y, r6.z, r42.z
1052[66b6807d_007d607e] dp2acc.mixed.low r31.y, r31.z, r27.y, r31.y
1053[66b68071_00716072] dp2acc.mixed.low r28.y, r28.z, r27.y, r28.y
1054[66b58061_00616002] dp2acc.mixed.low r24.y, r0.z, r26.w, r24.y
1055[66bc0096_00966001] dp2acc.mixed.low r37.z, r0.y, r30.x, r37.z
1056[66b68082_00826083] dp2acc.mixed.low r32.z, r32.w, r27.y, r32.z
1057[200cc002_00000083] mov.u32u32 r0.z, r32.w
1058[200cc001_00000094] mov.u32u32 r0.y, r37.x
1059[668d001a_40aa60a1] dp2acc.mixed.high r6.z, r40.y, r6.z, r42.z
1060[66b6807e_407d607e] dp2acc.mixed.high r31.z, r31.z, r27.y, r31.y
1061[66b68072_40716072] dp2acc.mixed.high r28.z, r28.z, r27.y, r28.y
1062[66b5806b_40616002] dp2acc.mixed.high r26.w, r0.z, r26.w, r24.y
1063[66b68083_40826083] dp2acc.mixed.high r32.w, r32.w, r27.y, r32.z
1064[66bc0096_40966001] dp2acc.mixed.high r37.z, r0.y, r30.x, r37.z
1065[200cc001_000000a2] mov.u32u32 r0.y, r40.z
1066[6690009b_009b608e] dp2acc.mixed.low r38.w, r35.z, r8.x, r38.w
1067[66900097_00976092] dp2acc.mixed.low r37.w, r36.z, r8.x, r37.w
1068[66b700a0_00a0608b] dp2acc.mixed.low r40.x, r34.w, r27.z, r40.x
1069[66b7009c_009c608f] dp2acc.mixed.low r39.x, r35.w, r27.z, r39.x
1070[66b70098_00986093] dp2acc.mixed.low r38.x, r36.w, r27.z, r38.x
1071[66ba009f_009f608b] dp2acc.mixed.low r39.w, r34.w, r29.x, r39.w
1072[669000b6_00b660a1] dp2acc.mixed.low r45.z, r40.y, r8.x, r45.z
1073[66df007e_007e607f] dp2acc.mixed.low r31.z, r31.w, r47.z, r31.z
1074[66df0072_00726073] dp2acc.mixed.low r28.z, r28.w, r47.z, r28.z
1075[66dd006b_006b6084] dp2acc.mixed.low r26.w, r33.x, r46.z, r26.w
1076[66df0083_00836084] dp2acc.mixed.low r32.w, r33.x, r47.z, r32.w
1077[66b7001a_001a6001] dp2acc.mixed.low r6.z, r0.y, r27.z, r6.z
1078[200cc001_000000a2] mov.u32u32 r0.y, r40.z
1079[6690009b_409b608e] dp2acc.mixed.high r38.w, r35.z, r8.x, r38.w
1080[66900097_40976092] dp2acc.mixed.high r37.w, r36.z, r8.x, r37.w
1081[66b700a0_40a0608b] dp2acc.mixed.high r40.x, r34.w, r27.z, r40.x
1082[66b7009c_409c608f] dp2acc.mixed.high r39.x, r35.w, r27.z, r39.x
1083[66b70098_40986093] dp2acc.mixed.high r38.x, r36.w, r27.z, r38.x
1084[66ba009f_409f608b] dp2acc.mixed.high r39.w, r34.w, r29.x, r39.w
1085[66df007f_407e607f] dp2acc.mixed.high r31.w, r31.w, r47.z, r31.z
1086[66df0073_40726073] dp2acc.mixed.high r28.w, r28.w, r47.z, r28.z
1087[66dd00ba_406b6084] dp2acc.mixed.high r46.z, r33.x, r46.z, r26.w
1088[66900020_40b660a1] dp2acc.mixed.high r8.x, r40.y, r8.x, r45.z
1089[66b7006e_401a6001] dp2acc.mixed.high r27.z, r0.y, r27.z, r6.z
1090[66df0084_40836084] dp2acc.mixed.high r33.x, r33.x, r47.z, r32.w
1091[200cc001_000000a2] mov.u32u32 r0.y, r40.z
1092[66ba009b_009b608f] dp2acc.mixed.low r38.w, r35.w, r29.x, r38.w
1093[66ba0097_00976093] dp2acc.mixed.low r37.w, r36.w, r29.x, r37.w
1094[66ba809f_009f608c] dp2acc.mixed.low r39.w, r35.x, r29.y, r39.w
1095[669a007f_007f6092] dp2acc.mixed.low r31.w, r36.z, r13.x, r31.w
1096[669a0073_0073608e] dp2acc.mixed.low r28.w, r35.z, r13.x, r28.w
1097[669500ba_00ba60a1] dp2acc.mixed.low r46.z, r40.y, r10.z, r46.z
1098[669a0084_008460a1] dp2acc.mixed.low r33.x, r40.y, r13.x, r33.x
1099[66ba0020_00206001] dp2acc.mixed.low r8.x, r0.y, r29.x, r8.x
1100[200cc001_000000a2] mov.u32u32 r0.y, r40.z
1101[200cc002_0000008d] mov.u32u32 r0.z, r35.y
1102[66ba009b_409b608f] dp2acc.mixed.high r38.w, r35.w, r29.x, r38.w
1103[66ba0097_40976093] dp2acc.mixed.high r37.w, r36.w, r29.x, r37.w
1104[66ba809f_409f608c] dp2acc.mixed.high r39.w, r35.x, r29.y, r39.w
1105[669a0092_407f6092] dp2acc.mixed.high r36.z, r36.z, r13.x, r31.w
1106[669a008e_4073608e] dp2acc.mixed.high r35.z, r35.z, r13.x, r28.w
1107[6695002a_40ba60a1] dp2acc.mixed.high r10.z, r40.y, r10.z, r46.z
1108[66ba0074_40206001] dp2acc.mixed.high r29.x, r0.y, r29.x, r8.x
1109[669a00a1_408460a1] dp2acc.mixed.high r40.y, r40.y, r13.x, r33.x
1110[200cc001_000000a2] mov.u32u32 r0.y, r40.z
1111[66bc808a_008a608b] dp2acc.mixed.low r34.z, r34.w, r30.y, r34.z
1112[66ba809b_009b6090] dp2acc.mixed.low r38.w, r36.x, r29.y, r38.w
1113[66db809f_009f6002] dp2acc.mixed.low r39.w, r0.z, r45.w, r39.w
1114[66bc8092_00926093] dp2acc.mixed.low r36.z, r36.w, r30.y, r36.z
1115[66bc808e_008e608f] dp2acc.mixed.low r35.z, r35.w, r30.y, r35.z
1116[66bc80a1_00a160a2] dp2acc.mixed.low r40.y, r40.z, r30.y, r40.y
1117[66bb002a_002a6001] dp2acc.mixed.low r10.z, r0.y, r29.z, r10.z
1118[200cc002_0000008d] mov.u32u32 r0.z, r35.y
1119[200cc001_000000a2] mov.u32u32 r0.y, r40.z
1120[66bc808b_408a608b] dp2acc.mixed.high r34.w, r34.w, r30.y, r34.z
1121[66ba809b_409b6090] dp2acc.mixed.high r38.w, r36.x, r29.y, r38.w
1122[66bc8093_40926093] dp2acc.mixed.high r36.w, r36.w, r30.y, r36.z
1123[66bc808f_408e608f] dp2acc.mixed.high r35.w, r35.w, r30.y, r35.z
1124[66db809f_409f6002] dp2acc.mixed.high r39.w, r0.z, r45.w, r39.w
1125[66bb0076_402a6001] dp2acc.mixed.high r29.z, r0.y, r29.z, r10.z
1126[66bc80a2_40a160a2] dp2acc.mixed.high r40.z, r40.z, r30.y, r40.y
1127[200cc002_00000091] mov.u32u32 r0.z, r36.y
1128[66b780a0_00a0608c] dp2acc.mixed.low r40.x, r35.x, r27.w, r40.x
1129[66b7809c_009c6090] dp2acc.mixed.low r39.x, r36.x, r27.w, r39.x
1130[66b78098_00986094] dp2acc.mixed.low r38.x, r37.x, r27.w, r38.x
1131[66b7806e_006e60a3] dp2acc.mixed.low r27.z, r40.w, r27.w, r27.z
1132[66ba8097_00976094] dp2acc.mixed.low r37.w, r37.x, r29.y, r37.w
1133[66ba8074_007460a3] dp2acc.mixed.low r29.x, r40.w, r29.y, r29.x
1134[66c0008b_008b608c] dp2acc.mixed.low r34.w, r35.x, r32.x, r34.w
1135[66c00093_00936094] dp2acc.mixed.low r36.w, r37.x, r32.x, r36.w
1136[66c0008f_008f6090] dp2acc.mixed.low r35.w, r36.x, r32.x, r35.w
1137[66bc0076_007660a3] dp2acc.mixed.low r29.z, r40.w, r30.x, r29.z
1138[66c000a2_00a260a3] dp2acc.mixed.low r40.z, r40.w, r32.x, r40.z
1139[66db809b_009b6002] dp2acc.mixed.low r38.w, r0.z, r45.w, r38.w
1140[200cc002_00000091] mov.u32u32 r0.z, r36.y
1141[66b780a0_40a0608c] dp2acc.mixed.high r40.x, r35.x, r27.w, r40.x
1142[66b7809c_409c6090] dp2acc.mixed.high r39.x, r36.x, r27.w, r39.x
1143[66b78098_40986094] dp2acc.mixed.high r38.x, r37.x, r27.w, r38.x
1144[66ba8097_40976094] dp2acc.mixed.high r37.w, r37.x, r29.y, r37.w
1145[66bc0078_407660a3] dp2acc.mixed.high r30.x, r40.w, r30.x, r29.z
1146[66db809b_409b6002] dp2acc.mixed.high r38.w, r0.z, r45.w, r38.w
1147[66c0008c_408b608c] dp2acc.mixed.high r35.x, r35.x, r32.x, r34.w
1148[66c00090_408f6090] dp2acc.mixed.high r36.x, r36.x, r32.x, r35.w
1149[66b7806f_406e60a3] dp2acc.mixed.high r27.w, r40.w, r27.w, r27.z
1150[66c00094_40936094] dp2acc.mixed.high r37.x, r37.x, r32.x, r36.w
1151[66ba8075_407460a3] dp2acc.mixed.high r29.y, r40.w, r29.y, r29.x
1152[200cc002_00000095] mov.u32u32 r0.z, r37.y
1153[66c000a3_40a260a3] dp2acc.mixed.high r40.w, r40.w, r32.x, r40.z
1154[66dd809e_009e608d] dp2acc.mixed.low r39.z, r35.y, r46.w, r39.z
1155[66dd809a_009a6091] dp2acc.mixed.low r38.z, r36.y, r46.w, r38.z
1156[66dd8096_00966095] dp2acc.mixed.low r37.z, r37.y, r46.w, r37.z
1157[66d580a0_00a0608d] dp2acc.mixed.low r40.x, r35.y, r42.w, r40.x
1158[66d5809c_009c6091] dp2acc.mixed.low r39.x, r36.y, r42.w, r39.x
1159[66d58098_00986095] dp2acc.mixed.low r38.x, r37.y, r42.w, r38.x
1160[66dd8078_007860a4] dp2acc.mixed.low r30.x, r41.x, r46.w, r30.x
1161[66df808c_008c608d] dp2acc.mixed.low r35.x, r35.y, r47.w, r35.x
1162[66df8090_00906091] dp2acc.mixed.low r36.x, r36.y, r47.w, r36.x
1163[66d5806f_006f60a4] dp2acc.mixed.low r27.w, r41.x, r42.w, r27.w
1164[66df8094_00946095] dp2acc.mixed.low r37.x, r37.y, r47.w, r37.x
1165[66db8075_007560a4] dp2acc.mixed.low r29.y, r41.x, r45.w, r29.y
1166[66db8097_00976002] dp2acc.mixed.low r37.w, r0.z, r45.w, r37.w
1167[66df80a3_00a360a4] dp2acc.mixed.low r40.w, r41.x, r47.w, r40.w
1168[200cc002_00000095] mov.u32u32 r0.z, r37.y
1169[66dd809e_409e608d] dp2acc.mixed.high r39.z, r35.y, r46.w, r39.z
1170[66dd809a_409a6091] dp2acc.mixed.high r38.z, r36.y, r46.w, r38.z
1171[66dd8096_40966095] dp2acc.mixed.high r37.z, r37.y, r46.w, r37.z
1172[66d580a0_40a0608d] dp2acc.mixed.high r40.x, r35.y, r42.w, r40.x
1173[66d5809c_409c6091] dp2acc.mixed.high r39.x, r36.y, r42.w, r39.x
1174[66d58098_40986095] dp2acc.mixed.high r38.x, r37.y, r42.w, r38.x
1175[66dd8092_407860a4] dp2acc.mixed.high r36.z, r41.x, r46.w, r30.x
1176[66df809d_408c608d] dp2acc.mixed.high r39.y, r35.y, r47.w, r35.x
1177[66df8099_40906091] dp2acc.mixed.high r38.y, r36.y, r47.w, r36.x
1178[66db8093_407560a4] dp2acc.mixed.high r36.w, r41.x, r45.w, r29.y
1179[66db8097_40976002] dp2acc.mixed.high r37.w, r0.z, r45.w, r37.w
1180[66df8095_40946095] dp2acc.mixed.high r37.y, r37.y, r47.w, r37.x
1181[66df8091_40a360a4] dp2acc.mixed.high r36.y, r41.x, r47.w, r40.w
1182[66d58094_406f60a4] dp2acc.mixed.high r37.x, r41.x, r42.w, r27.w
1183[00a00000_00000002] br p0.y, #l1185
1184[01000000_fffffd26] jump #l454
1185[425000a0_005300a0] l1185:
1185[425000a0_005300a0] sub.u r40.x, r40.x, r20.w
1186[4250009f_0053009f] sub.u r39.w, r39.w, r20.w
1187[4250009e_0053009e] sub.u r39.z, r39.z, r20.w
1188[4250009d_0053009d] sub.u r39.y, r39.y, r20.w
1189[4250009c_0066009c] sub.u r39.x, r39.x, r25.z
1190[4250009b_0066009b] sub.u r38.w, r38.w, r25.z
1191[4250009a_0066009a] sub.u r38.z, r38.z, r25.z
1192[42500099_00660099] sub.u r38.y, r38.y, r25.z
1193[42500098_00770098] sub.u r38.x, r38.x, r29.w
1194[42500097_00770097] sub.u r37.w, r37.w, r29.w
1195[42500096_00770096] sub.u r37.z, r37.z, r29.w
1196[42500095_00770095] sub.u r37.y, r37.y, r29.w
1197[42500094_00890094] sub.u r37.x, r37.x, r34.y
1198[42500093_00890093] sub.u r36.w, r36.w, r34.y
1199[42500092_00890092] sub.u r36.z, r36.z, r34.y
1200[42500091_00890091] sub.u r36.y, r36.y, r34.y
1201[40700ba5_00520045] (rpt3)mul.f r41.y, (r)r17.y, r20.z
1202[40700ba9_00650045] (rpt3)mul.f r42.y, (r)r17.y, r25.y
1203[40700bad_007b0045] (rpt3)mul.f r43.y, (r)r17.y, r30.w
1204[201440a0_000000a0] cov.s32f32 r40.x, r40.x
1205[2014409f_0000009f] cov.s32f32 r39.w, r39.w
1206[2014409e_0000009e] cov.s32f32 r39.z, r39.z
1207[2014409d_0000009d] cov.s32f32 r39.y, r39.y
1208[2014409c_0000009c] cov.s32f32 r39.x, r39.x
1209[2014409b_0000009b] cov.s32f32 r38.w, r38.w
1210[2014409a_0000009a] cov.s32f32 r38.z, r38.z
1211[20144099_00000099] cov.s32f32 r38.y, r38.y
1212[20144098_00000098] cov.s32f32 r38.x, r38.x
1213[20144097_00000097] cov.s32f32 r37.w, r37.w
1214[20144096_00000096] cov.s32f32 r37.z, r37.z
1215[20144095_00000095] cov.s32f32 r37.y, r37.y
1216[20144094_00000094] cov.s32f32 r37.x, r37.x
1217[20144093_00000093] cov.s32f32 r36.w, r36.w
1218[20144092_00000092] cov.s32f32 r36.z, r36.z
1219[20144091_00000091] cov.s32f32 r36.y, r36.y
1220[40700b45_00880045] (rpt3)mul.f r17.y, (r)r17.y, r34.x
1221[63d28016_001600a0] mad.f32 r5.z, r40.x, r41.y, r5.z
1222[63d30012_0012009f] mad.f32 r4.z, r39.w, r41.z, r4.z
1223[63d3800e_000e009e] mad.f32 r3.z, r39.z, r41.w, r3.z
1224[63d4000a_000a009d] mad.f32 r2.z, r39.y, r42.x, r2.z
1225[63d48015_0015009c] mad.f32 r5.y, r39.x, r42.y, r5.y
1226[63d50011_0011009b] mad.f32 r4.y, r38.w, r42.z, r4.y
1227[63d5800d_000d009a] mad.f32 r3.y, r38.z, r42.w, r3.y
1228[63d60009_00090099] mad.f32 r2.y, r38.y, r43.x, r2.y
1229[63d68014_00140098] mad.f32 r5.x, r38.x, r43.y, r5.x
1230[63d70010_00100097] mad.f32 r4.x, r37.w, r43.z, r4.x
1231[63d7800c_000c0096] mad.f32 r3.x, r37.z, r43.w, r3.x
1232[63d80008_00080095] mad.f32 r2.x, r37.y, r44.x, r2.x
1233[63a28013_00130094] mad.f32 r4.w, r37.x, r17.y, r4.w
1234[63a3000f_000f0093] mad.f32 r3.w, r36.w, r17.z, r3.w
1235[63a3800b_000b0092] mad.f32 r2.w, r36.z, r17.w, r2.w
1236[63a40007_00070091] mad.f32 r1.w, r36.y, r18.x, r1.w
1237[01000000_fffffbfa] jump #l207
1238[4a1000c6_201000c6] l1238:
1238[4a1000c6_201000c6] (jp)add.u r49.z, r49.z, 16
1239[01000000_fffffb4d] jump #l36
1240[06820000_00000000] l1240:
1240[06820000_00000000] predt
1241[46f000d3_2010100c] shr.b r52.w, c3.x, 16
1242[465000d4_100c00c1] mull.u r53.x, r48.y, c3.x
1243[46f000d5_201000c1] shr.b r53.y, r48.y, 16
1244[465000d3_00d300c1] mull.u r52.w, r48.y, r52.w
1245[465000d5_00d5100c] mull.u r53.y, c3.x, r53.y
1246[46d000d3_201000d3] shl.b r52.w, r52.w, 16
1247[46d000d5_201000d5] shl.b r53.y, r53.y, 16
1248[421000d3_00d400d3] add.u r52.w, r52.w, r53.x
1249[421000d5_00d300d5] add.u r53.y, r53.y, r52.w
1250[46d000b1_20020004] shl.b r44.y, r1.x, 2
1251[202cc0b2_00000006] mov.u32u32 r44.z, c1.z
1252[202cc0b3_00000007] mov.u32u32 r44.w, c1.w
1253[00000000_00000000] nop
1254[421818b1_00b100d5] (ss)(nop3) add.u r44.y, r53.y, r44.y
1255[00000200_00000000] (rpt2)nop
1256[c0d765b1_0180002c] stg.a.u32 g[r44.z+(r44.y<<2)], r5.z, 1
1257[07820000_00000000] prede
1258[00000600_00000000] (rpt6)nop
1259[421000b4_20010005] add.u r45.x, r1.y, 1
1260[421000b5_20020005] add.u r45.y, r1.y, 2
1261[421008b6_20030005] (nop1) add.u r45.z, r1.y, 3
1262[42904900_100a00b4] (rpt1)cmps.u.lt hr0.x, (r)r45.x, c2.z
1263[429000fa_100a00b6] cmps.u.lt p0.z, r45.z, c2.z
1264[42904002_100a00b6] cmps.u.lt hr0.z, r45.z, c2.z
1265[438808f8_0000000c] (nop3) and.b p0.x, hr3.x, hr0.x
1266[00000200_00000000] (rpt2)nop
1267[06820000_00000000] predt
1268[46f000d6_2010100c] shr.b r53.z, c3.x, 16
1269[465000d7_100c00c1] mull.u r53.w, r48.y, c3.x
1270[46f000d8_201000c1] shr.b r54.x, r48.y, 16
1271[465000d6_00d600c1] mull.u r53.z, r48.y, r53.z
1272[465000d8_00d8100c] mull.u r54.x, c3.x, r54.x
1273[46d000d6_201000d6] shl.b r53.z, r53.z, 16
1274[46d000d8_201000d8] shl.b r54.x, r54.x, 16
1275[421000d6_00d700d6] add.u r53.z, r53.z, r53.w
1276[421000d8_00d600d8] add.u r54.x, r54.x, r53.z
1277[421000d8_200100d8] add.u r54.x, r54.x, 1
1278[46d00002_20020004] shl.b r0.z, r1.x, 2
1279[202cc017_00000007] mov.u32u32 r5.w, c1.w
1280[202cd016_00000006] (ss)mov.u32u32 r5.z, c1.z
1281[00000000_00000000] nop
1282[42180802_000200d8] (nop3) add.u r0.z, r54.x, r0.z
1283[00000200_00000000] (rpt2)nop
1284[c0d62d02_01800024] stg.a.u32 g[r5.z+(r0.z<<2)], r4.z, 1
1285[07820000_00000000] prede
1286[00000600_00000000] (rpt6)nop
1287[438808f8_0001000c] (nop3) and.b p0.x, hr3.x, hr0.y
1288[00000200_00000000] (rpt2)nop
1289[06820000_00000000] predt
1290[46f000d9_2010100c] shr.b r54.y, c3.x, 16
1291[465000da_100c00c1] mull.u r54.z, r48.y, c3.x
1292[46f000db_201000c1] shr.b r54.w, r48.y, 16
1293[465000d9_00d900c1] mull.u r54.y, r48.y, r54.y
1294[465000db_00db100c] mull.u r54.w, c3.x, r54.w
1295[46d000d9_201000d9] shl.b r54.y, r54.y, 16
1296[46d000db_201000db] shl.b r54.w, r54.w, 16
1297[421000d9_00da00d9] add.u r54.y, r54.y, r54.z
1298[421000db_00d900db] add.u r54.w, r54.w, r54.y
1299[421000db_200200db] add.u r54.w, r54.w, 2
1300[46d00018_20020004] shl.b r6.x, r1.x, 2
1301[202cc019_00000006] mov.u32u32 r6.y, c1.z
1302[202cc01a_00000007] mov.u32u32 r6.z, c1.w
1303[00000000_00000000] nop
1304[42181818_001800db] (ss)(nop3) add.u r6.x, r54.w, r6.x
1305[00000200_00000000] (rpt2)nop
1306[c0d63318_0180001c] stg.a.u32 g[r6.y+(r6.x<<2)], r3.z, 1
1307[07820000_00000000] prede
1308[00000600_00000000] (rpt6)nop
1309[438808f8_0002000c] (nop3) and.b p0.x, hr3.x, hr0.z
1310[00000200_00000000] (rpt2)nop
1311[06820000_00000000] predt
1312[46f000dc_2010100c] shr.b r55.x, c3.x, 16
1313[465000dd_100c00c1] mull.u r55.y, r48.y, c3.x
1314[46f000de_201000c1] shr.b r55.z, r48.y, 16
1315[465000dc_00dc00c1] mull.u r55.x, r48.y, r55.x
1316[465000de_00de100c] mull.u r55.z, c3.x, r55.z
1317[46d000dc_201000dc] shl.b r55.x, r55.x, 16
1318[46d000de_201000de] shl.b r55.z, r55.z, 16
1319[421000dc_00dd00dc] add.u r55.x, r55.x, r55.y
1320[421000de_00dc00de] add.u r55.z, r55.z, r55.x
1321[421000de_200300de] add.u r55.z, r55.z, 3
1322[46d0001b_20020004] shl.b r6.w, r1.x, 2
1323[202cc01c_00000006] mov.u32u32 r7.x, c1.z
1324[202cc01d_00000007] mov.u32u32 r7.y, c1.w
1325[00000000_00000000] nop
1326[4218181b_001b00de] (ss)(nop3) add.u r6.w, r55.z, r6.w
1327[00000200_00000000] (rpt2)nop
1328[c0d6391b_01800014] stg.a.u32 g[r7.x+(r6.w<<2)], r2.z, 1
1329[07820000_00000000] prede
1330[00000600_00000000] (rpt6)nop
1331[421000c2_200100c1] add.u r48.z, r48.y, 1
1332[421000c3_200200c1] add.u r48.w, r48.y, 2
1333[421000c4_200300c1] add.u r49.x, r48.y, 3
1334[42904aca_100b00c2] (rpt2)cmps.u.lt hr50.z, (r)r48.z, c2.w
1335[438010f8_000c00ca] (ss)and.b p0.x, hr50.z, hr3.x
1336[43800a3c_000c00ca] (rpt2)and.b hr15.x, (r)hr50.z, hr3.x
1337[00000200_00000000] (rpt2)nop
1338[06820000_00000000] predt
1339[46f000c7_2010100c] shr.b r49.w, c3.x, 16
1340[465000c8_100c00c2] mull.u r50.x, r48.z, c3.x
1341[46f000c9_201000c2] shr.b r50.y, r48.z, 16
1342[465000c7_00c700c2] mull.u r49.w, r48.z, r49.w
1343[465000c9_00c9100c] mull.u r50.y, c3.x, r50.y
1344[46d000c7_201000c7] shl.b r49.w, r49.w, 16
1345[46d000c9_201000c9] shl.b r50.y, r50.y, 16
1346[421000c7_00c800c7] add.u r49.w, r49.w, r50.x
1347[421000c9_00c700c9] add.u r50.y, r50.y, r49.w
1348[46d00020_20020004] shl.b r8.x, r1.x, 2
1349[202cc021_00000006] mov.u32u32 r8.y, c1.z
1350[202cc022_00000007] mov.u32u32 r8.z, c1.w
1351[00000000_00000000] nop
1352[42181820_002000c9] (ss)(nop3) add.u r8.x, r50.y, r8.x
1353[00000200_00000000] (rpt2)nop
1354[c0d64320_0180002a] stg.a.u32 g[r8.y+(r8.x<<2)], r5.y, 1
1355[07820000_00000000] prede
1356[00000600_00000000] (rpt6)nop
1357[438808f8_0000003c] (nop3) and.b p0.x, hr15.x, hr0.x
1358[00000200_00000000] (rpt2)nop
1359[06820000_00000000] predt
1360[46f000ca_2010100c] shr.b r50.z, c3.x, 16
1361[465000cb_100c00c2] mull.u r50.w, r48.z, c3.x
1362[46f000cc_201000c2] shr.b r51.x, r48.z, 16
1363[465000ca_00ca00c2] mull.u r50.z, r48.z, r50.z
1364[465000cc_00cc100c] mull.u r51.x, c3.x, r51.x
1365[46d000ca_201000ca] shl.b r50.z, r50.z, 16
1366[46d000cc_201000cc] shl.b r51.x, r51.x, 16
1367[421000ca_00cb00ca] add.u r50.z, r50.z, r50.w
1368[421000cc_00ca00cc] add.u r51.x, r51.x, r50.z
1369[421000cc_200100cc] add.u r51.x, r51.x, 1
1370[46d00023_20020004] shl.b r8.w, r1.x, 2
1371[202cc024_00000006] mov.u32u32 r9.x, c1.z
1372[202cc025_00000007] mov.u32u32 r9.y, c1.w
1373[00000000_00000000] nop
1374[42181823_002300cc] (ss)(nop3) add.u r8.w, r51.x, r8.w
1375[00000200_00000000] (rpt2)nop
1376[c0d64923_01800022] stg.a.u32 g[r9.x+(r8.w<<2)], r4.y, 1
1377[07820000_00000000] prede
1378[00000600_00000000] (rpt6)nop
1379[438808f8_0001003c] (nop3) and.b p0.x, hr15.x, hr0.y
1380[00000200_00000000] (rpt2)nop
1381[06820000_00000000] predt
1382[46f000cd_2010100c] shr.b r51.y, c3.x, 16
1383[465000ce_100c00c2] mull.u r51.z, r48.z, c3.x
1384[46f000cf_201000c2] shr.b r51.w, r48.z, 16
1385[465000cd_00cd00c2] mull.u r51.y, r48.z, r51.y
1386[465000cf_00cf100c] mull.u r51.w, c3.x, r51.w
1387[46d000cd_201000cd] shl.b r51.y, r51.y, 16
1388[46d000cf_201000cf] shl.b r51.w, r51.w, 16
1389[421000cd_00ce00cd] add.u r51.y, r51.y, r51.z
1390[421000cf_00cd00cf] add.u r51.w, r51.w, r51.y
1391[421000cf_200200cf] add.u r51.w, r51.w, 2
1392[46d00026_20020004] shl.b r9.z, r1.x, 2
1393[202cc027_00000006] mov.u32u32 r9.w, c1.z
1394[202cc028_00000007] mov.u32u32 r10.x, c1.w
1395[00000000_00000000] nop
1396[42181826_002600cf] (ss)(nop3) add.u r9.z, r51.w, r9.z
1397[00000200_00000000] (rpt2)nop
1398[c0d64f26_0180001a] stg.a.u32 g[r9.w+(r9.z<<2)], r3.y, 1
1399[07820000_00000000] prede
1400[00000600_00000000] (rpt6)nop
1401[438808f8_0002003c] (nop3) and.b p0.x, hr15.x, hr0.z
1402[00000200_00000000] (rpt2)nop
1403[06820000_00000000] predt
1404[46f000d0_2010100c] shr.b r52.x, c3.x, 16
1405[465000d1_100c00c2] mull.u r52.y, r48.z, c3.x
1406[465000d0_00d000c2] mull.u r52.x, r48.z, r52.x
1407[46d000d0_201000d0] shl.b r52.x, r52.x, 16
1408[46f000c2_201000c2] shr.b r48.z, r48.z, 16
1409[421000d0_00d100d0] add.u r52.x, r52.x, r52.y
1410[465000c2_00c2100c] mull.u r48.z, c3.x, r48.z
1411[46d000c2_201000c2] shl.b r48.z, r48.z, 16
1412[421000c2_00d000c2] add.u r48.z, r48.z, r52.x
1413[421000c2_200300c2] add.u r48.z, r48.z, 3
1414[46d00029_20020004] shl.b r10.y, r1.x, 2
1415[202cc02a_00000006] mov.u32u32 r10.z, c1.z
1416[202cc02b_00000007] mov.u32u32 r10.w, c1.w
1417[00000000_00000000] nop
1418[42181829_002900c2] (ss)(nop3) add.u r10.y, r48.z, r10.y
1419[00000200_00000000] (rpt2)nop
1420[c0d65529_01800012] stg.a.u32 g[r10.z+(r10.y<<2)], r2.y, 1
1421[07820000_00000000] prede
1422[00000600_00000000] (rpt6)nop
1423[438808f8_000c00cb] (nop3) and.b p0.x, hr50.w, hr3.x
1424[00000200_00000000] (rpt2)nop
1425[06820000_00000000] predt
1426[46f000d2_2010100c] shr.b r52.z, c3.x, 16
1427[465000d3_100c00c3] mull.u r52.w, r48.w, c3.x
1428[46f000d4_201000c3] shr.b r53.x, r48.w, 16
1429[465000d2_00d200c3] mull.u r52.z, r48.w, r52.z
1430[465000d4_00d4100c] mull.u r53.x, c3.x, r53.x
1431[46d000d2_201000d2] shl.b r52.z, r52.z, 16
1432[46d000d4_201000d4] shl.b r53.x, r53.x, 16
1433[421000d2_00d300d2] add.u r52.z, r52.z, r52.w
1434[421000d4_00d200d4] add.u r53.x, r53.x, r52.z
1435[46d0002c_20020004] shl.b r11.x, r1.x, 2
1436[202cc02d_00000006] mov.u32u32 r11.y, c1.z
1437[202cc02e_00000007] mov.u32u32 r11.z, c1.w
1438[00000000_00000000] nop
1439[4218182c_002c00d4] (ss)(nop3) add.u r11.x, r53.x, r11.x
1440[00000200_00000000] (rpt2)nop
1441[c0d65b2c_01800028] stg.a.u32 g[r11.y+(r11.x<<2)], r5.x, 1
1442[07820000_00000000] prede
1443[00000600_00000000] (rpt6)nop
1444[438808f8_0000003d] (nop3) and.b p0.x, hr15.y, hr0.x
1445[00000200_00000000] (rpt2)nop
1446[06820000_00000000] predt
1447[46f000d5_2010100c] shr.b r53.y, c3.x, 16
1448[465000d6_100c00c3] mull.u r53.z, r48.w, c3.x
1449[46f000d7_201000c3] shr.b r53.w, r48.w, 16
1450[465000d5_00d500c3] mull.u r53.y, r48.w, r53.y
1451[465000d7_00d7100c] mull.u r53.w, c3.x, r53.w
1452[46d000d5_201000d5] shl.b r53.y, r53.y, 16
1453[46d000d7_201000d7] shl.b r53.w, r53.w, 16
1454[421000d5_00d600d5] add.u r53.y, r53.y, r53.z
1455[421000d7_00d500d7] add.u r53.w, r53.w, r53.y
1456[421000d7_200100d7] add.u r53.w, r53.w, 1
1457[46d0002f_20020004] shl.b r11.w, r1.x, 2
1458[202cc030_00000006] mov.u32u32 r12.x, c1.z
1459[202cc031_00000007] mov.u32u32 r12.y, c1.w
1460[00000000_00000000] nop
1461[4218182f_002f00d7] (ss)(nop3) add.u r11.w, r53.w, r11.w
1462[00000200_00000000] (rpt2)nop
1463[c0d6612f_01800020] stg.a.u32 g[r12.x+(r11.w<<2)], r4.x, 1
1464[07820000_00000000] prede
1465[00000600_00000000] (rpt6)nop
1466[438808f8_0001003d] (nop3) and.b p0.x, hr15.y, hr0.y
1467[00000200_00000000] (rpt2)nop
1468[06820000_00000000] predt
1469[46f000d8_2010100c] shr.b r54.x, c3.x, 16
1470[465000d9_100c00c3] mull.u r54.y, r48.w, c3.x
1471[46f000da_201000c3] shr.b r54.z, r48.w, 16
1472[465000d8_00d800c3] mull.u r54.x, r48.w, r54.x
1473[465000da_00da100c] mull.u r54.z, c3.x, r54.z
1474[46d000d8_201000d8] shl.b r54.x, r54.x, 16
1475[46d000da_201000da] shl.b r54.z, r54.z, 16
1476[421000d8_00d900d8] add.u r54.x, r54.x, r54.y
1477[421000da_00d800da] add.u r54.z, r54.z, r54.x
1478[421000da_200200da] add.u r54.z, r54.z, 2
1479[46d00032_20020004] shl.b r12.z, r1.x, 2
1480[202cc033_00000006] mov.u32u32 r12.w, c1.z
1481[202cc034_00000007] mov.u32u32 r13.x, c1.w
1482[00000000_00000000] nop
1483[42181832_003200da] (ss)(nop3) add.u r12.z, r54.z, r12.z
1484[00000200_00000000] (rpt2)nop
1485[c0d66732_01800018] stg.a.u32 g[r12.w+(r12.z<<2)], r3.x, 1
1486[07820000_00000000] prede
1487[00000600_00000000] (rpt6)nop
1488[438808f8_0002003d] (nop3) and.b p0.x, hr15.y, hr0.z
1489[00000200_00000000] (rpt2)nop
1490[06820000_00000000] predt
1491[46f000db_2010100c] shr.b r54.w, c3.x, 16
1492[465000dc_100c00c3] mull.u r55.x, r48.w, c3.x
1493[465000db_00db00c3] mull.u r54.w, r48.w, r54.w
1494[46d000db_201000db] shl.b r54.w, r54.w, 16
1495[46f000c3_201000c3] shr.b r48.w, r48.w, 16
1496[421000db_00dc00db] add.u r54.w, r54.w, r55.x
1497[465000c3_00c3100c] mull.u r48.w, c3.x, r48.w
1498[46d000c3_201000c3] shl.b r48.w, r48.w, 16
1499[421000c3_00db00c3] add.u r48.w, r48.w, r54.w
1500[421000c3_200300c3] add.u r48.w, r48.w, 3
1501[46d00035_20020004] shl.b r13.y, r1.x, 2
1502[202cc036_00000006] mov.u32u32 r13.z, c1.z
1503[202cc037_00000007] mov.u32u32 r13.w, c1.w
1504[00000000_00000000] nop
1505[42181835_003500c3] (ss)(nop3) add.u r13.y, r48.w, r13.y
1506[00000200_00000000] (rpt2)nop
1507[c0d66d35_01800010] stg.a.u32 g[r13.z+(r13.y<<2)], r2.x, 1
1508[07820000_00000000] prede
1509[00000600_00000000] (rpt6)nop
1510[438808f8_000c00cc] (nop3) and.b p0.x, hr51.x, hr3.x
1511[00000200_00000000] (rpt2)nop
1512[06820000_00000000] predt
1513[46f000dd_2010100c] shr.b r55.y, c3.x, 16
1514[465000de_100c00c4] mull.u r55.z, r49.x, c3.x
1515[46f000df_201000c4] shr.b r55.w, r49.x, 16
1516[465000dd_00dd00c4] mull.u r55.y, r49.x, r55.y
1517[465000df_00df100c] mull.u r55.w, c3.x, r55.w
1518[46d000dd_201000dd] shl.b r55.y, r55.y, 16
1519[46d000df_201000df] shl.b r55.w, r55.w, 16
1520[421000dd_00de00dd] add.u r55.y, r55.y, r55.z
1521[421000df_00dd00df] add.u r55.w, r55.w, r55.y
1522[46d00038_20020004] shl.b r14.x, r1.x, 2
1523[202cc039_00000006] mov.u32u32 r14.y, c1.z
1524[202cc03a_00000007] mov.u32u32 r14.z, c1.w
1525[00000000_00000000] nop
1526[42181838_003800df] (ss)(nop3) add.u r14.x, r55.w, r14.x
1527[00000200_00000000] (rpt2)nop
1528[c0d67338_01800026] stg.a.u32 g[r14.y+(r14.x<<2)], r4.w, 1
1529[07820000_00000000] prede
1530[00000600_00000000] (rpt6)nop
1531[438808f8_0000003e] (nop3) and.b p0.x, hr15.z, hr0.x
1532[00000200_00000000] (rpt2)nop
1533[06820000_00000000] predt
1534[46f000c0_2010100c] shr.b r48.x, c3.x, 16
1535[465000c1_100c00c4] mull.u r48.y, r49.x, c3.x
1536[46f000c2_201000c4] shr.b r48.z, r49.x, 16
1537[465000c0_00c000c4] mull.u r48.x, r49.x, r48.x
1538[465000c2_00c2100c] mull.u r48.z, c3.x, r48.z
1539[46d000c0_201000c0] shl.b r48.x, r48.x, 16
1540[46d000c2_201000c2] shl.b r48.z, r48.z, 16
1541[421000c0_00c100c0] add.u r48.x, r48.x, r48.y
1542[421000c2_00c000c2] add.u r48.z, r48.z, r48.x
1543[421000c2_200100c2] add.u r48.z, r48.z, 1
1544[46d0003b_20020004] shl.b r14.w, r1.x, 2
1545[202cc03c_00000006] mov.u32u32 r15.x, c1.z
1546[202cc03d_00000007] mov.u32u32 r15.y, c1.w
1547[00000000_00000000] nop
1548[4218183b_003b00c2] (ss)(nop3) add.u r14.w, r48.z, r14.w
1549[00000200_00000000] (rpt2)nop
1550[c0d6793b_0180001e] stg.a.u32 g[r15.x+(r14.w<<2)], r3.w, 1
1551[07820000_00000000] prede
1552[00000600_00000000] (rpt6)nop
1553[438808f8_0001003e] (nop3) and.b p0.x, hr15.z, hr0.y
1554[00000200_00000000] (rpt2)nop
1555[06820000_00000000] predt
1556[46f000c3_2010100c] shr.b r48.w, c3.x, 16
1557[465000c5_100c00c4] mull.u r49.y, r49.x, c3.x
1558[46f000c7_201000c4] shr.b r49.w, r49.x, 16
1559[465000c3_00c300c4] mull.u r48.w, r49.x, r48.w
1560[465000c7_00c7100c] mull.u r49.w, c3.x, r49.w
1561[46d000c3_201000c3] shl.b r48.w, r48.w, 16
1562[46d000c7_201000c7] shl.b r49.w, r49.w, 16
1563[421000c3_00c500c3] add.u r48.w, r48.w, r49.y
1564[421000c7_00c300c7] add.u r49.w, r49.w, r48.w
1565[421000c7_200200c7] add.u r49.w, r49.w, 2
1566[46d0003e_20020004] shl.b r15.z, r1.x, 2
1567[202cc03f_00000006] mov.u32u32 r15.w, c1.z
1568[202cc040_00000007] mov.u32u32 r16.x, c1.w
1569[00000000_00000000] nop
1570[4218183e_003e00c7] (ss)(nop3) add.u r15.z, r49.w, r15.z
1571[00000200_00000000] (rpt2)nop
1572[c0d67f3e_01800016] stg.a.u32 g[r15.w+(r15.z<<2)], r2.w, 1
1573[07820000_00000000] prede
1574[00000600_00000000] (rpt6)nop
1575[438808f9_000c00cc] (nop3) and.b p0.y, hr51.x, hr3.x
1576[00000200_00000000] (rpt2)nop
1577[00b0a020_00000012] brao !p0.y, !p0.z, #l1595
1578[46f000c8_2010100c] shr.b r50.x, c3.x, 16
1579[465000c9_100c00c4] mull.u r50.y, r49.x, c3.x
1580[465000c8_00c800c4] mull.u r50.x, r49.x, r50.x
1581[46d000c8_201000c8] shl.b r50.x, r50.x, 16
1582[46f000c4_201000c4] shr.b r49.x, r49.x, 16
1583[421000c8_00c900c8] add.u r50.x, r50.x, r50.y
1584[465000c4_00c4100c] mull.u r49.x, c3.x, r49.x
1585[46d000c4_201000c4] shl.b r49.x, r49.x, 16
1586[421000c4_00c800c4] add.u r49.x, r49.x, r50.x
1587[421000c4_200300c4] add.u r49.x, r49.x, 3
1588[46d00004_20020004] shl.b r1.x, r1.x, 2
1589[202cc041_00000006] mov.u32u32 r16.y, c1.z
1590[202cc042_00000007] mov.u32u32 r16.z, c1.w
1591[00000000_00000000] nop
1592[42181804_000400c4] (ss)(nop3) add.u r1.x, r49.x, r1.x
1593[00000200_00000000] (rpt2)nop
1594[c0d68304_0180000e] stg.a.u32 g[r16.y+(r1.x<<2)], r1.w, 1
1595[0b000000_00000000] l1595:
1595[0b000000_00000000] (jp)end
1596[00000000_00000000] nop
1597[00000000_00000000] nop
1598[00000000_00000000] nop
1599[00000000_00000000] nop
