  0[03820000_00000008] shps #l8
  1[02820000_00000007] getone #l8
  2[46f000c3_20021007] shr.b r48.w, c1.w, 2
  3[421000c4_27ff1009] add.u r49.x, c2.y, -1
  4[00001000_00000000] (ss)nop
  5[c7060010_01800186] stc.u32 c[16], r48.w, 1
  6[c7060011_01800188] stc.u32 c[17], r49.x, 1
  7[14021000_00000000] (sy)(ss)shpe
  8[4ed000c0_200700c0] l8:
  8[4ed000c0_200700c0] (jp)shl.b r48.x, r48.x, 7
  9[46d000c1_200200c1] shl.b r48.y, r48.y, 2
 10[429040ca_100900c1] cmps.u.lt hr50.z, r48.y, c2.y
 11[20244003_00000006] mov.f32f32 r0.w, c1.z
 12[42101004_000000c0] (ss)add.u r1.x, r48.x, r0.x
 13[42ad00f9_200000ca] (nop2) cmps.s.ne p0.y, hr50.z, h(0)
 14[46d80805_20020004] (nop3) shl.b r1.y, r1.x, 2
 15[429000f8_10080005] cmps.u.lt p0.x, r1.y, c2.x
 16[4290400c_10080005] cmps.u.lt hr3.x, r1.y, c2.x
 17[00b00000_0000060e] br !p0.y, #l1567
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
 36[429340ce_100600c6] l36:
 36[429340ce_100600c6] cmps.u.ge hr51.z, r49.z, c1.z
 37[42ad18f9_200000ce] (ss)(nop3) cmps.s.ne p0.y, hr51.z, h(0)
 38[00000200_00000000] (rpt2)nop
 39[00a00000_00000495] br p0.y, #l1212
 40[425000c8_00c61006] sub.u r50.x, c1.z, r49.z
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
127[46500829_10060027] (nop1) mull.u r10.y, r9.w, c1.z
128[61818029_00290027] madsh.m16 r10.y, r9.w, r0.w, r10.y
129[4210002c_002a002c] add.u r11.x, r11.x, r10.z
130[61938027_00299006] (nop2) madsh.m16 r9.w, c1.z, r9.w, r10.y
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
149[202cc032_00000002] mov.u32u32 r12.z, c0.z
150[202cc033_00000003] mov.u32u32 r12.w, c0.w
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
161[202cc039_00000002] mov.u32u32 r14.y, c0.z
162[61938027_00381025] madsh.m16 r9.w, c9.y, r9.w, r14.x
163[202cc03a_00000003] mov.u32u32 r14.z, c0.w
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
173[202cc03c_00000002] mov.u32u32 r15.x, c0.z
174[61938027_003b1025] madsh.m16 r9.w, c9.y, r9.w, r14.w
175[202cc03d_00000003] mov.u32u32 r15.y, c0.w
176[00000100_00000000] (rpt1)nop
177[42180827_00272045] (nop3) add.u r9.w, 69, r9.w
178[00000200_00000000] (rpt2)nop
179[c0060034_04cf004f] ldg.a.u32 r13.x, g[r15.x+(r9.w<<2)], 4
180[07020000_00000000] predf
181[4650003e_20490027] mull.u r15.z, r9.w, 73
182[202cc03f_00000002] mov.u32u32 r15.w, c0.z
183[202cc040_00000003] mov.u32u32 r16.x, c0.w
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
193[42100017_20800017] add.u r5.w, r5.w, 128
194[429008f8_10080005] (nop1) cmps.u.lt p0.x, r1.y, c2.x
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
211[00906020_000003e7] brao !p0.x, !p0.y, #l1210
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
257[46500042_10060004] mull.u r16.z, r1.x, c1.z
258[202cc043_00000000] mov.u32u32 r16.w, c0.x
259[61818042_00420004] madsh.m16 r16.z, r1.x, r0.w, r16.z
260[202cc044_00000001] mov.u32u32 r17.x, c0.y
261[61820042_00421006] madsh.m16 r16.z, c1.z, r1.x, r16.z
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
459[421000a2_00cd0042] add.u r40.z, r16.z, r51.y
460[421000cd_200100cd] add.u r51.y, r51.y, 1
461[204cc0a4_00000000] mov.u32u32 r41.x, 0
462[204cc0aa_00000000] mov.u32u32 r42.z, 0
463[204cc0b0_00000000] mov.u32u32 r44.x, 0
464[46d000a3_200200a2] shl.b r40.w, r40.z, 2
465[204cc0ba_00000000] mov.u32u32 r46.z, 0
466[204cc0a1_03030303] mov.u32u32 r40.y, 0x3030303
467[46d010b5_200400d0] (ss)shl.b r45.y, r52.x, 4
468[421000a9_200100a3] add.u r42.y, r40.w, 1
469[421000af_200200a3] add.u r43.w, r40.w, 2
470[421000b9_200300a3] add.u r46.y, r40.w, 3
471[a0003fa5_00000147] isam.1d (u32)(xyzw)r41.y, r40.w, s#0, t#0
472[46d009b6_200400d1] (rpt1)shl.b r45.z, (r)r52.y, 4
473[46d000b8_200400ce] shl.b r46.x, r51.z, 4
474[c046001c_04ad4001] ldl.u32 r7.x, l[r45.y], 4
475[429300f9_200400cd] cmps.u.ge p0.y, r51.y, 4
476[a0003fab_00000153] isam.1d (u32)(xyzw)r42.w, r42.y, s#0, t#0
477[00000000_00000000] nop
478[a0003fb1_0000015f] isam.1d (u32)(xyzw)r44.y, r43.w, s#0, t#0
479[00000000_00000000] nop
480[a0003fbb_00000173] isam.1d (u32)(xyzw)r46.w, r46.y, s#0, t#0
481[00000000_00000000] nop
482[c046002d_04ad8001] ldl.u32 r11.y, l[r45.z], 4
483[00000000_00000000] nop
484[c0460037_04adc001] ldl.u32 r13.w, l[r45.w], 4
485[00000000_00000000] nop
486[c0460049_04ae0001] ldl.u32 r18.y, l[r46.x], 4
487[c0460054_04ad4021] ldl.u32 r21.x, l[r45.y+16], 4
488[c046005d_04ad8021] ldl.u32 r23.y, l[r45.z+16], 4
489[c0460068_04adc021] ldl.u32 r26.x, l[r45.w+16], 4
490[c0460070_04ae0021] ldl.u32 r28.x, l[r46.x+16], 4
491[c046007c_04ad4041] ldl.u32 r31.x, l[r45.y+32], 4
492[c0460080_04ad8041] ldl.u32 r32.x, l[r45.z+32], 4
493[c0460084_04adc041] ldl.u32 r33.x, l[r45.w+32], 4
494[c046008a_04ae0041] ldl.u32 r34.z, l[r46.x+32], 4
495[53900017_102600a5] (sy)and.b r5.w, r41.y, c9.z
496[43900021_102600ab] and.b r8.y, r42.w, c9.z
497[43900027_102600b1] and.b r9.w, r44.y, c9.z
498[6452841b_00a13002] shrm r6.w, 2, r41.y, r40.y
499[64558425_00a13002] shrm r9.y, 2, r42.w, r40.y
500[6458842b_00a13002] shrm r10.w, 2, r44.y, r40.y
501[64528420_00a13004] shrm r8.x, 4, r41.y, r40.y
502[64558426_00a13004] shrm r9.z, 4, r42.w, r40.y
503[6458842c_00a13004] shrm r11.x, 4, r44.y, r40.y
504[645584ab_00a13006] shrm r42.w, 6, r42.w, r40.y
505[668b90a0_00a0601c] (ss)dp2acc.mixed.low r40.x, r7.x, r5.w, r40.x
506[6690809f_009f601c] dp2acc.mixed.low r39.w, r7.x, r8.y, r39.w
507[200cc002_0000001d] mov.u32u32 r0.z, r7.y
508[6693809e_009e601c] dp2acc.mixed.low r39.z, r7.x, r9.w, r39.z
509[668b80a0_40a0601c] dp2acc.mixed.high r40.x, r7.x, r5.w, r40.x
510[6690809f_409f601c] dp2acc.mixed.high r39.w, r7.x, r8.y, r39.w
511[668b809c_009c602d] dp2acc.mixed.low r39.x, r11.y, r5.w, r39.x
512[6693809e_409e601c] dp2acc.mixed.high r39.z, r7.x, r9.w, r39.z
513[668d80a0_00a0601d] dp2acc.mixed.low r40.x, r7.y, r6.w, r40.x
514[6692809f_009f6002] dp2acc.mixed.low r39.w, r0.z, r9.y, r39.w
515[200cc002_0000001d] mov.u32u32 r0.z, r7.y
516[200cc001_0000001e] mov.u32u32 r0.y, r7.z
517[6693809a_009a602d] dp2acc.mixed.low r38.z, r11.y, r9.w, r38.z
518[668b809c_409c602d] dp2acc.mixed.high r39.x, r11.y, r5.w, r39.x
519[6695809e_009e601d] dp2acc.mixed.low r39.z, r7.y, r10.w, r39.z
520[668d80a0_40a0601d] dp2acc.mixed.high r40.x, r7.y, r6.w, r40.x
521[6692809f_409f6002] dp2acc.mixed.high r39.w, r0.z, r9.y, r39.w
522[6693809a_409a602d] dp2acc.mixed.high r38.z, r11.y, r9.w, r38.z
523[668d809c_009c602e] dp2acc.mixed.low r39.x, r11.z, r6.w, r39.x
524[6695809e_409e601d] dp2acc.mixed.high r39.z, r7.y, r10.w, r39.z
525[669000a0_00a06001] dp2acc.mixed.low r40.x, r0.y, r8.x, r40.x
526[6693009f_009f601e] dp2acc.mixed.low r39.w, r7.z, r9.z, r39.w
527[200cc001_0000001e] mov.u32u32 r0.y, r7.z
528[200cc002_0000001f] mov.u32u32 r0.z, r7.w
529[6695809a_009a602e] dp2acc.mixed.low r38.z, r11.z, r10.w, r38.z
530[668d809c_409c602e] dp2acc.mixed.high r39.x, r11.z, r6.w, r39.x
531[6693009f_409f601e] dp2acc.mixed.high r39.w, r7.z, r9.z, r39.w
532[6696009e_009e6001] dp2acc.mixed.low r39.z, r0.y, r11.x, r39.z
533[200cc001_0000001e] mov.u32u32 r0.y, r7.z
534[645284a5_00a13006] shrm r41.y, 6, r41.y, r40.y
535[6695809a_409a602e] dp2acc.mixed.high r38.z, r11.z, r10.w, r38.z
536[6690009c_009c602f] dp2acc.mixed.low r39.x, r11.w, r8.x, r39.x
537[66d5809f_009f6002] dp2acc.mixed.low r39.w, r0.z, r42.w, r39.w
538[669000a0_40a06001] dp2acc.mixed.high r40.x, r0.y, r8.x, r40.x
539[200cc002_0000001f] mov.u32u32 r0.z, r7.w
540[200cc001_0000001e] mov.u32u32 r0.y, r7.z
541[645884b1_00a13006] shrm r44.y, 6, r44.y, r40.y
542[6696009a_009a602f] dp2acc.mixed.low r38.z, r11.w, r11.x, r38.z
543[6690009c_409c602f] dp2acc.mixed.high r39.x, r11.w, r8.x, r39.x
544[66d280a0_00a0601f] dp2acc.mixed.low r40.x, r7.w, r41.y, r40.x
545[66d5809f_409f6002] dp2acc.mixed.high r39.w, r0.z, r42.w, r39.w
546[6696009e_409e6001] dp2acc.mixed.high r39.z, r0.y, r11.x, r39.z
547[200cc002_0000002d] mov.u32u32 r0.z, r11.y
548[43900018_102600a6] and.b r6.x, r41.z, c9.z
549[43900031_102600bb] and.b r12.y, r46.w, c9.z
550[6696009a_409a602f] dp2acc.mixed.high r38.z, r11.w, r11.x, r38.z
551[66d2809c_009c6030] dp2acc.mixed.low r39.x, r12.x, r41.y, r39.x
552[66d280a0_40a0601f] dp2acc.mixed.high r40.x, r7.w, r41.y, r40.x
553[66d8809e_009e601f] dp2acc.mixed.low r39.z, r7.w, r44.y, r39.z
554[200cc001_00000054] mov.u32u32 r0.y, r21.x
555[6690809b_009b6002] dp2acc.mixed.low r38.w, r0.z, r8.y, r38.w
556[200cc002_0000002d] mov.u32u32 r0.z, r11.y
557[43900028_102600b2] and.b r10.x, r44.z, c9.z
558[66d8809a_009a6030] dp2acc.mixed.low r38.z, r12.x, r44.y, r38.z
559[66d2809c_409c6030] dp2acc.mixed.high r39.x, r12.x, r41.y, r39.x
560[66d8809e_409e601f] dp2acc.mixed.high r39.z, r7.w, r44.y, r39.z
561[668c00a0_00a06001] dp2acc.mixed.low r40.x, r0.y, r6.x, r40.x
562[66988099_00996002] dp2acc.mixed.low r38.y, r0.z, r12.y, r38.y
563[200cc001_00000054] mov.u32u32 r0.y, r21.x
564[200cc002_0000002d] mov.u32u32 r0.z, r11.y
565[66d8809a_409a6030] dp2acc.mixed.high r38.z, r12.x, r44.y, r38.z
566[668c009c_009c605d] dp2acc.mixed.low r39.x, r23.y, r6.x, r39.x
567[6694009e_009e6001] dp2acc.mixed.low r39.z, r0.y, r10.x, r39.z
568[6690809b_409b6002] dp2acc.mixed.high r38.w, r0.z, r8.y, r38.w
569[200cc001_00000054] mov.u32u32 r0.y, r21.x
570[200cc002_0000002d] mov.u32u32 r0.z, r11.y
571[6453043b_00a13002] shrm r14.w, 2, r41.z, r40.y
572[6694009a_009a605d] dp2acc.mixed.low r38.z, r23.y, r10.x, r38.z
573[668c009c_409c605d] dp2acc.mixed.high r39.x, r23.y, r6.x, r39.x
574[668c00a0_40a06001] dp2acc.mixed.high r40.x, r0.y, r6.x, r40.x
575[6698802d_40996002] dp2acc.mixed.high r11.y, r0.z, r12.y, r38.y
576[200cc002_00000037] mov.u32u32 r0.z, r13.w
577[6459043f_00a13002] shrm r15.w, 2, r44.z, r40.y
578[668b8098_00986037] dp2acc.mixed.low r38.x, r13.w, r5.w, r38.x
579[6694009a_409a605d] dp2acc.mixed.high r38.z, r23.y, r10.x, r38.z
580[669d809c_009c605e] dp2acc.mixed.low r39.x, r23.z, r14.w, r39.x
581[669d80a0_00a06055] dp2acc.mixed.low r40.x, r21.y, r14.w, r40.x
582[200cc001_00000054] mov.u32u32 r0.y, r21.x
583[66908097_00976002] dp2acc.mixed.low r37.w, r0.z, r8.y, r37.w
584[200cc002_00000037] mov.u32u32 r0.z, r13.w
585[6453043c_00a13004] shrm r15.x, 4, r41.z, r40.y
586[66938096_00966037] dp2acc.mixed.low r37.z, r13.w, r9.w, r37.z
587[668b8098_40986037] dp2acc.mixed.high r38.x, r13.w, r5.w, r38.x
588[669f809a_009a605e] dp2acc.mixed.low r38.z, r23.z, r15.w, r38.z
589[669d809c_409c605e] dp2acc.mixed.high r39.x, r23.z, r14.w, r39.x
590[669d80a0_40a06055] dp2acc.mixed.high r40.x, r21.y, r14.w, r40.x
591[6694009e_409e6001] dp2acc.mixed.high r39.z, r0.y, r10.x, r39.z
592[66988095_00956002] dp2acc.mixed.low r37.y, r0.z, r12.y, r37.y
593[200cc001_00000056] mov.u32u32 r0.y, r21.z
594[200cc002_00000037] mov.u32u32 r0.z, r13.w
595[6459044d_00a13004] shrm r19.y, 4, r44.z, r40.y
596[66938096_40966037] dp2acc.mixed.high r37.z, r13.w, r9.w, r37.z
597[668d8098_00986038] dp2acc.mixed.low r38.x, r14.x, r6.w, r38.x
598[669f809a_409a605e] dp2acc.mixed.high r38.z, r23.z, r15.w, r38.z
599[669e009c_009c605f] dp2acc.mixed.low r39.x, r23.w, r15.x, r39.x
600[669e00a0_00a06001] dp2acc.mixed.low r40.x, r0.y, r15.x, r40.x
601[66908097_40976002] dp2acc.mixed.high r37.w, r0.z, r8.y, r37.w
602[200cc001_00000056] mov.u32u32 r0.y, r21.z
603[200cc002_00000037] mov.u32u32 r0.z, r13.w
604[645d8435_00a13002] shrm r13.y, 2, r46.w, r40.y
605[645304a6_00a13006] shrm r41.z, 6, r41.z, r40.y
606[66958096_00966038] dp2acc.mixed.low r37.z, r14.x, r10.w, r37.z
607[668d8098_40986038] dp2acc.mixed.high r38.x, r14.x, r6.w, r38.x
608[66a6809a_009a605f] dp2acc.mixed.low r38.z, r23.w, r19.y, r38.z
609[669e009c_409c605f] dp2acc.mixed.high r39.x, r23.w, r15.x, r39.x
610[669e00a0_40a06001] dp2acc.mixed.high r40.x, r0.y, r15.x, r40.x
611[66988037_40956002] dp2acc.mixed.high r13.w, r0.z, r12.y, r37.y
612[200cc001_00000060] mov.u32u32 r0.y, r24.x
613[645904b2_00a13006] shrm r44.z, 6, r44.z, r40.y
614[66928097_00976038] dp2acc.mixed.low r37.w, r14.x, r9.y, r37.w
615[66958096_40966038] dp2acc.mixed.high r37.z, r14.x, r10.w, r37.z
616[66900098_00986039] dp2acc.mixed.low r38.x, r14.y, r8.x, r38.x
617[66a6809a_409a605f] dp2acc.mixed.high r38.z, r23.w, r19.y, r38.z
618[669a8037_00376038] dp2acc.mixed.low r13.w, r14.x, r13.y, r13.w
619[66d3009c_009c6001] dp2acc.mixed.low r39.x, r0.y, r41.z, r39.x
620[200cc001_00000060] mov.u32u32 r0.y, r24.x
621[645d8436_00a13004] shrm r13.z, 4, r46.w, r40.y
622[66928097_40976038] dp2acc.mixed.high r37.w, r14.x, r9.y, r37.w
623[66960096_00966039] dp2acc.mixed.low r37.z, r14.y, r11.x, r37.z
624[66900098_40986039] dp2acc.mixed.high r38.x, r14.y, r8.x, r38.x
625[66d9009a_009a6001] dp2acc.mixed.low r38.z, r0.y, r44.z, r38.z
626[669a8038_40376038] dp2acc.mixed.high r14.x, r14.x, r13.y, r13.w
627[200cc001_00000060] mov.u32u32 r0.y, r24.x
628[66930097_00976039] dp2acc.mixed.low r37.w, r14.y, r9.z, r37.w
629[66960096_40966039] dp2acc.mixed.high r37.z, r14.y, r11.x, r37.z
630[66d28098_0098603a] dp2acc.mixed.low r38.x, r14.z, r41.y, r38.x
631[669b0038_00386039] dp2acc.mixed.low r14.x, r14.y, r13.z, r14.x
632[66d3009c_409c6001] dp2acc.mixed.high r39.x, r0.y, r41.z, r39.x
633[200cc001_00000060] mov.u32u32 r0.y, r24.x
634[669f809e_009e6055] dp2acc.mixed.low r39.z, r21.y, r15.w, r39.z
635[200cc002_00000049] mov.u32u32 r0.z, r18.y
636[645d84bb_00a13006] shrm r46.w, 6, r46.w, r40.y
637[66930097_40976039] dp2acc.mixed.high r37.w, r14.y, r9.z, r37.w
638[66d88096_0096603a] dp2acc.mixed.low r37.z, r14.z, r44.y, r37.z
639[66d28098_4098603a] dp2acc.mixed.high r38.x, r14.z, r41.y, r38.x
640[66d9009a_409a6001] dp2acc.mixed.high r38.z, r0.y, r44.z, r38.z
641[669b0039_40386039] dp2acc.mixed.high r14.y, r14.y, r13.z, r14.x
642[200cc001_00000068] mov.u32u32 r0.y, r26.x
643[669f809e_409e6055] dp2acc.mixed.high r39.z, r21.y, r15.w, r39.z
644[66908093_00936002] dp2acc.mixed.low r36.w, r0.z, r8.y, r36.w
645[66d58097_0097603a] dp2acc.mixed.low r37.w, r14.z, r42.w, r37.w
646[66d88096_4096603a] dp2acc.mixed.high r37.z, r14.z, r44.y, r37.z
647[66dd8039_0039603a] dp2acc.mixed.low r14.y, r14.z, r46.w, r14.y
648[668c0098_00986001] dp2acc.mixed.low r38.x, r0.y, r6.x, r38.x
649[200cc002_00000049] mov.u32u32 r0.z, r18.y
650[200cc001_00000068] mov.u32u32 r0.y, r26.x
651[43900032_102600bc] and.b r12.z, r47.x, c9.z
652[6692809b_009b602e] dp2acc.mixed.low r38.w, r11.z, r9.y, r38.w
653[66a6809e_009e6056] dp2acc.mixed.low r39.z, r21.z, r19.y, r39.z
654[66d58097_4097603a] dp2acc.mixed.high r37.w, r14.z, r42.w, r37.w
655[66908021_40936002] dp2acc.mixed.high r8.y, r0.z, r8.y, r36.w
656[66940096_00966001] dp2acc.mixed.low r37.z, r0.y, r10.x, r37.z
657[66dd803a_4039603a] dp2acc.mixed.high r14.z, r14.z, r46.w, r14.y
658[200cc002_00000049] mov.u32u32 r0.z, r18.y
659[200cc001_00000068] mov.u32u32 r0.y, r26.x
660[668b8094_00946049] dp2acc.mixed.low r37.x, r18.y, r5.w, r37.x
661[66938092_00926049] dp2acc.mixed.low r36.z, r18.y, r9.w, r36.z
662[66d300a0_00a06057] dp2acc.mixed.low r40.x, r21.w, r41.z, r40.x
663[6692809b_409b602e] dp2acc.mixed.high r38.w, r11.z, r9.y, r38.w
664[66a6809e_409e6056] dp2acc.mixed.high r39.z, r21.z, r19.y, r39.z
665[66988091_00916002] dp2acc.mixed.low r36.y, r0.z, r12.y, r36.y
666[6699003a_003a6001] dp2acc.mixed.low r14.z, r0.y, r12.z, r14.z
667[200cc002_00000049] mov.u32u32 r0.z, r18.y
668[200cc001_00000068] mov.u32u32 r0.y, r26.x
669[43900019_102600a7] and.b r6.y, r41.w, c9.z
670[43900022_102600ac] and.b r8.z, r43.x, c9.z
671[668b8017_40946049] dp2acc.mixed.high r5.w, r18.y, r5.w, r37.x
672[66938027_40926049] dp2acc.mixed.high r9.w, r18.y, r9.w, r36.z
673[66d300a0_40a06057] dp2acc.mixed.high r40.x, r21.w, r41.z, r40.x
674[6693009b_009b602f] dp2acc.mixed.low r38.w, r11.w, r9.z, r38.w
675[66d9009e_009e6057] dp2acc.mixed.low r39.z, r21.w, r44.z, r39.z
676[668c0098_40986001] dp2acc.mixed.high r38.x, r0.y, r6.x, r38.x
677[66988049_40916002] dp2acc.mixed.high r18.y, r0.z, r12.y, r36.y
678[c046008e_04ad4061] ldl.u32 r35.z, l[r45.y+48], 4
679[c0460092_04ad8061] ldl.u32 r36.z, l[r45.z+48], 4
680[200cc001_00000068] mov.u32u32 r0.y, r26.x
681[43900029_102600b3] and.b r10.y, r44.w, c9.z
682[66928021_0021604a] dp2acc.mixed.low r8.y, r18.z, r9.y, r8.y
683[66910097_00976068] dp2acc.mixed.low r37.w, r26.x, r8.z, r37.w
684[668d8017_0017604a] dp2acc.mixed.low r5.w, r18.z, r6.w, r5.w
685[66958027_0027604a] dp2acc.mixed.low r9.w, r18.z, r10.w, r9.w
686[668c80a0_00a0607c] dp2acc.mixed.low r40.x, r31.x, r6.y, r40.x
687[6693009b_409b602f] dp2acc.mixed.high r38.w, r11.w, r9.z, r38.w
688[66d9009e_409e6057] dp2acc.mixed.high r39.z, r21.w, r44.z, r39.z
689[669d8098_00986069] dp2acc.mixed.low r38.x, r26.y, r14.w, r38.x
690[669a8049_0049604a] dp2acc.mixed.low r18.y, r18.z, r13.y, r18.y
691[66940096_40966001] dp2acc.mixed.high r37.z, r0.y, r10.x, r37.z
692[200cc001_00000068] mov.u32u32 r0.y, r26.x
693[64538450_00a13002] shrm r20.x, 2, r41.w, r40.y
694[6691009f_009f6054] dp2acc.mixed.low r39.w, r21.x, r8.z, r39.w
695[66928025_4021604a] dp2acc.mixed.high r9.y, r18.z, r9.y, r8.y
696[66910097_40976068] dp2acc.mixed.high r37.w, r26.x, r8.z, r37.w
697[668d801b_4017604a] dp2acc.mixed.high r6.w, r18.z, r6.w, r5.w
698[6695802b_4027604a] dp2acc.mixed.high r10.w, r18.z, r10.w, r9.w
699[668c80a0_40a0607c] dp2acc.mixed.high r40.x, r31.x, r6.y, r40.x
700[66d5809b_009b6030] dp2acc.mixed.low r38.w, r12.x, r42.w, r38.w
701[6694809e_009e607c] dp2acc.mixed.low r39.z, r31.x, r10.y, r39.z
702[669d8098_40986069] dp2acc.mixed.high r38.x, r26.y, r14.w, r38.x
703[669f8096_00966069] dp2acc.mixed.low r37.z, r26.y, r15.w, r37.z
704[66990068_403a6001] dp2acc.mixed.high r26.x, r0.y, r12.z, r14.z
705[669a804a_4049604a] dp2acc.mixed.high r18.z, r18.z, r13.y, r18.y
706[200cc001_0000006a] mov.u32u32 r0.y, r26.z
707[6456043d_00a13002] shrm r15.y, 2, r43.x, r40.y
708[6459845a_00a13002] shrm r22.z, 2, r44.w, r40.y
709[200cc002_00000055] mov.u32u32 r0.z, r21.y
710[6691009f_409f6054] dp2acc.mixed.high r39.w, r21.x, r8.z, r39.w
711[66930025_0025604b] dp2acc.mixed.low r9.y, r18.w, r9.z, r9.y
712[6690001b_001b604b] dp2acc.mixed.low r6.w, r18.w, r8.x, r6.w
713[6696002b_002b604b] dp2acc.mixed.low r10.w, r18.w, r11.x, r10.w
714[66a800a0_00a0607d] dp2acc.mixed.low r40.x, r31.y, r20.x, r40.x
715[66d5809b_409b6030] dp2acc.mixed.high r38.w, r12.x, r42.w, r38.w
716[6694809e_409e607c] dp2acc.mixed.high r39.z, r31.x, r10.y, r39.z
717[669f8096_40966069] dp2acc.mixed.high r37.z, r26.y, r15.w, r37.z
718[669b004a_004a604b] dp2acc.mixed.low r18.z, r18.w, r13.z, r18.z
719[669e0098_00986001] dp2acc.mixed.low r38.x, r0.y, r15.x, r38.x
720[200cc001_0000006a] mov.u32u32 r0.y, r26.z
721[64538451_00a13004] shrm r20.y, 4, r41.w, r40.y
722[6698809d_009d601c] dp2acc.mixed.low r39.y, r7.x, r12.y, r39.y
723[669e809f_009f6002] dp2acc.mixed.low r39.w, r0.z, r15.y, r39.w
724[66930026_4025604b] dp2acc.mixed.high r9.z, r18.w, r9.z, r9.y
725[66900020_401b604b] dp2acc.mixed.high r8.x, r18.w, r8.x, r6.w
726[6696002c_402b604b] dp2acc.mixed.high r11.x, r18.w, r11.x, r10.w
727[66a800a0_40a0607d] dp2acc.mixed.high r40.x, r31.y, r20.x, r40.x
728[6691009b_009b605d] dp2acc.mixed.low r38.w, r23.y, r8.z, r38.w
729[66ad009e_009e607d] dp2acc.mixed.low r39.z, r31.y, r22.z, r39.z
730[66a68096_0096606a] dp2acc.mixed.low r37.z, r26.z, r19.y, r37.z
731[669e0098_40986001] dp2acc.mixed.high r38.x, r0.y, r15.x, r38.x
732[200cc002_00000055] mov.u32u32 r0.z, r21.y
733[669b004b_404a604b] dp2acc.mixed.high r18.w, r18.w, r13.z, r18.z
734[6456043e_00a13004] shrm r15.z, 4, r43.x, r40.y
735[6459845b_00a13004] shrm r22.w, 4, r44.w, r40.y
736[668c809c_009c6080] dp2acc.mixed.low r39.x, r32.x, r6.y, r39.x
737[6698801c_409d601c] dp2acc.mixed.high r7.x, r7.x, r12.y, r39.y
738[66d58026_0026604c] dp2acc.mixed.low r9.z, r19.x, r42.w, r9.z
739[66d28020_0020604c] dp2acc.mixed.low r8.x, r19.x, r41.y, r8.x
740[66d8802c_002c604c] dp2acc.mixed.low r11.x, r19.x, r44.y, r11.x
741[66a880a0_00a0607e] dp2acc.mixed.low r40.x, r31.z, r20.y, r40.x
742[6691009b_409b605d] dp2acc.mixed.high r38.w, r23.y, r8.z, r38.w
743[66ad009e_409e607d] dp2acc.mixed.high r39.z, r31.y, r22.z, r39.z
744[66a68096_4096606a] dp2acc.mixed.high r37.z, r26.z, r19.y, r37.z
745[66d30098_0098606b] dp2acc.mixed.low r38.x, r26.w, r41.z, r38.x
746[669e809f_409f6002] dp2acc.mixed.high r39.w, r0.z, r15.y, r39.w
747[66dd804b_004b604c] dp2acc.mixed.low r18.w, r19.x, r46.w, r18.w
748[669a802d_002d602e] dp2acc.mixed.low r11.y, r11.z, r13.y, r11.y
749[6694809a_009a6080] dp2acc.mixed.low r38.z, r32.x, r10.y, r38.z
750[645384a7_00a13006] shrm r41.w, 6, r41.w, r40.y
751[200cc001_00000070] mov.u32u32 r0.y, r28.x
752[668c809c_409c6080] dp2acc.mixed.high r39.x, r32.x, r6.y, r39.x
753[669a801c_001c601d] dp2acc.mixed.low r7.x, r7.y, r13.y, r7.x
754[66d580ab_4026604c] dp2acc.mixed.high r42.w, r19.x, r42.w, r9.z
755[66d280a5_4020604c] dp2acc.mixed.high r41.y, r19.x, r41.y, r8.x
756[66d880b1_402c604c] dp2acc.mixed.high r44.y, r19.x, r44.y, r11.x
757[66a880a0_40a0607e] dp2acc.mixed.high r40.x, r31.z, r20.y, r40.x
758[669e809b_009b605e] dp2acc.mixed.low r38.w, r23.z, r15.y, r38.w
759[66ad809e_009e607e] dp2acc.mixed.low r39.z, r31.z, r22.w, r39.z
760[66d90096_0096606b] dp2acc.mixed.low r37.z, r26.w, r44.z, r37.z
761[66d30098_4098606b] dp2acc.mixed.high r38.x, r26.w, r41.z, r38.x
762[669f009f_009f6056] dp2acc.mixed.low r39.w, r21.z, r15.z, r39.w
763[66dd804c_404b604c] dp2acc.mixed.high r19.x, r19.x, r46.w, r18.w
764[645604ac_00a13006] shrm r43.x, 6, r43.x, r40.y
765[645984b3_00a13006] shrm r44.w, 6, r44.w, r40.y
766[200cc002_00000069] mov.u32u32 r0.z, r26.y
767[669a802e_402d602e] dp2acc.mixed.high r11.z, r11.z, r13.y, r11.y
768[6694809a_409a6080] dp2acc.mixed.high r38.z, r32.x, r10.y, r38.z
769[66a8009c_009c6081] dp2acc.mixed.low r39.x, r32.y, r20.x, r39.x
770[669a801d_401c601d] dp2acc.mixed.high r7.y, r7.y, r13.y, r7.x
771[669100ab_00ab6070] dp2acc.mixed.low r42.w, r28.x, r8.z, r42.w
772[668c00a5_00a56070] dp2acc.mixed.low r41.y, r28.x, r6.x, r41.y
773[669400b1_00b16070] dp2acc.mixed.low r44.y, r28.x, r10.x, r44.y
774[66d380a0_00a0607f] dp2acc.mixed.low r40.x, r31.w, r41.w, r40.x
775[669e809b_409b605e] dp2acc.mixed.high r38.w, r23.z, r15.y, r38.w
776[66ad809e_409e607e] dp2acc.mixed.high r39.z, r31.z, r22.w, r39.z
777[66d90096_4096606b] dp2acc.mixed.high r37.z, r26.w, r44.z, r37.z
778[668c8098_00986084] dp2acc.mixed.low r38.x, r33.x, r6.y, r38.x
779[669f009f_409f6056] dp2acc.mixed.high r39.w, r21.z, r15.z, r39.w
780[6699004c_004c6001] dp2acc.mixed.low r19.x, r0.y, r12.z, r19.x
781[200cc001_00000070] mov.u32u32 r0.y, r28.x
782[4390001a_102600a8] and.b r6.z, r42.x, c9.z
783[669e8097_00976002] dp2acc.mixed.low r37.w, r0.z, r15.y, r37.w
784[669b002e_002e602f] dp2acc.mixed.low r11.z, r11.w, r13.z, r11.z
785[66ad009a_009a6081] dp2acc.mixed.low r38.z, r32.y, r22.z, r38.z
786[66a8009c_409c6081] dp2acc.mixed.high r39.x, r32.y, r20.x, r39.x
787[669b001d_001d601e] dp2acc.mixed.low r7.y, r7.z, r13.z, r7.y
788[66910022_40ab6070] dp2acc.mixed.high r8.z, r28.x, r8.z, r42.w
789[668c0018_40a56070] dp2acc.mixed.high r6.x, r28.x, r6.x, r41.y
790[66940028_40b16070] dp2acc.mixed.high r10.x, r28.x, r10.x, r44.y
791[66d380a0_40a0607f] dp2acc.mixed.high r40.x, r31.w, r41.w, r40.x
792[669f009b_009b605f] dp2acc.mixed.low r38.w, r23.w, r15.z, r38.w
793[66d9809e_009e607f] dp2acc.mixed.low r39.z, r31.w, r44.w, r39.z
794[66948096_00966084] dp2acc.mixed.low r37.z, r33.x, r10.y, r37.z
795[668c8098_40986084] dp2acc.mixed.high r38.x, r33.x, r6.y, r38.x
796[66d6009f_009f6057] dp2acc.mixed.low r39.w, r21.w, r43.x, r39.w
797[200cc002_00000069] mov.u32u32 r0.z, r26.y
798[66990070_404c6001] dp2acc.mixed.high r28.x, r0.y, r12.z, r19.x
799[200cd001_0000008e] (ss)mov.u32u32 r0.y, r35.z
800[43900023_102600ad] and.b r8.w, r43.y, c9.z
801[4390002a_102600b4] and.b r10.z, r45.x, c9.z
802[669b002f_402e602f] dp2acc.mixed.high r11.w, r11.w, r13.z, r11.z
803[66ad009a_409a6081] dp2acc.mixed.high r38.z, r32.y, r22.z, r38.z
804[66a8809c_009c6082] dp2acc.mixed.low r39.x, r32.z, r20.y, r39.x
805[669b001e_401d601e] dp2acc.mixed.high r7.z, r7.z, r13.z, r7.y
806[669f009b_409b605f] dp2acc.mixed.high r38.w, r23.w, r15.z, r38.w
807[66d9809e_409e607f] dp2acc.mixed.high r39.z, r31.w, r44.w, r39.z
808[66948096_40966084] dp2acc.mixed.high r37.z, r33.x, r10.y, r37.z
809[66a80098_00986085] dp2acc.mixed.low r38.x, r33.y, r20.x, r38.x
810[66d6009f_409f6057] dp2acc.mixed.high r39.w, r21.w, r43.x, r39.w
811[669e8097_40976002] dp2acc.mixed.high r37.w, r0.z, r15.y, r37.w
812[668d00a0_00a06001] dp2acc.mixed.low r40.x, r0.y, r6.z, r40.x
813[200cc001_0000008e] mov.u32u32 r0.y, r35.z
814[669d8018_00186071] dp2acc.mixed.low r6.x, r28.y, r14.w, r6.x
815[66dd802f_002f6030] dp2acc.mixed.low r11.w, r12.x, r46.w, r11.w
816[66ad809a_009a6082] dp2acc.mixed.low r38.z, r32.z, r22.w, r38.z
817[66a8809c_409c6082] dp2acc.mixed.high r39.x, r32.z, r20.y, r39.x
818[66dd801e_001e601f] dp2acc.mixed.low r7.z, r7.w, r46.w, r7.z
819[66d6009b_009b6060] dp2acc.mixed.low r38.w, r24.x, r43.x, r38.w
820[66ad0096_00966085] dp2acc.mixed.low r37.z, r33.y, r22.z, r37.z
821[66a80098_40986085] dp2acc.mixed.high r38.x, r33.y, r20.x, r38.x
822[6691809f_009f607c] dp2acc.mixed.low r39.w, r31.x, r8.w, r39.w
823[669f0097_0097606a] dp2acc.mixed.low r37.w, r26.z, r15.z, r37.w
824[6695009e_009e6001] dp2acc.mixed.low r39.z, r0.y, r10.z, r39.z
825[200cc001_0000008e] mov.u32u32 r0.y, r35.z
826[64568458_00a13002] shrm r22.x, 2, r43.y, r40.y
827[669d803b_40186071] dp2acc.mixed.high r14.w, r28.y, r14.w, r6.x
828[66dd8030_402f6030] dp2acc.mixed.high r12.x, r12.x, r46.w, r11.w
829[66ad809a_409a6082] dp2acc.mixed.high r38.z, r32.z, r22.w, r38.z
830[66d3809c_009c6083] dp2acc.mixed.low r39.x, r32.w, r41.w, r39.x
831[66dd801f_401e601f] dp2acc.mixed.high r7.w, r7.w, r46.w, r7.z
832[66d6009b_409b6060] dp2acc.mixed.high r38.w, r24.x, r43.x, r38.w
833[66ad0096_40966085] dp2acc.mixed.high r37.z, r33.y, r22.z, r37.z
834[66a88098_00986086] dp2acc.mixed.low r38.x, r33.z, r20.y, r38.x
835[6691809f_409f607c] dp2acc.mixed.high r39.w, r31.x, r8.w, r39.w
836[669f0097_4097606a] dp2acc.mixed.high r37.w, r26.z, r15.z, r37.w
837[668d00a0_40a06001] dp2acc.mixed.high r40.x, r0.y, r6.z, r40.x
838[200cc001_0000008e] mov.u32u32 r0.y, r35.z
839[64540462_00a13002] shrm r24.z, 2, r42.x, r40.y
840[64540463_00a13004] shrm r24.w, 4, r42.x, r40.y
841[64568459_00a13004] shrm r22.y, 4, r43.y, r40.y
842[43900024_102600ae] and.b r9.x, r43.z, c9.z
843[64570464_00a13002] shrm r25.x, 2, r43.z, r40.y
844[64570467_00a13004] shrm r25.w, 4, r43.z, r40.y
845[645a046c_00a13002] shrm r27.x, 2, r45.x, r40.y
846[645a046d_00a13004] shrm r27.y, 4, r45.x, r40.y
847[645e044e_00a13002] shrm r19.z, 2, r47.x, r40.y
848[645e044f_00a13004] shrm r19.w, 4, r47.x, r40.y
849[43900033_102600bd] and.b r12.w, r47.y, c9.z
850[645e845c_00a13002] shrm r23.x, 2, r47.y, r40.y
851[645e8461_00a13004] shrm r24.y, 4, r47.y, r40.y
852[43900034_102600be] and.b r13.x, r47.z, c9.z
853[645f046e_00a13002] shrm r27.z, 2, r47.z, r40.y
854[645f046f_00a13004] shrm r27.w, 4, r47.z, r40.y
855[645404a8_00a13006] shrm r42.x, 6, r42.x, r40.y
856[645684ad_00a13006] shrm r43.y, 6, r43.y, r40.y
857[645704ae_00a13006] shrm r43.z, 6, r43.z, r40.y
858[645a04b4_00a13006] shrm r45.x, 6, r45.x, r40.y
859[645e04bc_00a13006] shrm r47.x, 6, r47.x, r40.y
860[645e84bd_00a13006] shrm r47.y, 6, r47.y, r40.y
861[645f04be_00a13006] shrm r47.z, 6, r47.z, r40.y
862[c04600a1_04adc061] ldl.u32 r40.y, l[r45.w+48], 4
863[669e8022_00226071] dp2acc.mixed.low r8.z, r28.y, r15.y, r8.z
864[669e003b_003b6072] dp2acc.mixed.low r14.w, r28.z, r15.x, r14.w
865[66990030_0030605d] dp2acc.mixed.low r12.x, r23.y, r12.z, r12.x
866[66d9809a_009a6083] dp2acc.mixed.low r38.z, r32.w, r44.w, r38.z
867[66d3809c_409c6083] dp2acc.mixed.high r39.x, r32.w, r41.w, r39.x
868[6699001f_001f6054] dp2acc.mixed.low r7.w, r21.x, r12.z, r7.w
869[6691809b_009b6080] dp2acc.mixed.low r38.w, r32.x, r8.w, r38.w
870[66ad8096_00966086] dp2acc.mixed.low r37.z, r33.z, r22.w, r37.z
871[66a88098_40986086] dp2acc.mixed.high r38.x, r33.z, r20.y, r38.x
872[66ac009f_009f607d] dp2acc.mixed.low r39.w, r31.y, r22.x, r39.w
873[66d60097_0097606b] dp2acc.mixed.low r37.w, r26.w, r43.x, r37.w
874[6695009e_409e6001] dp2acc.mixed.high r39.z, r0.y, r10.z, r39.z
875[200cc001_00000092] mov.u32u32 r0.y, r36.z
876[669e803d_40226071] dp2acc.mixed.high r15.y, r28.y, r15.y, r8.z
877[669e003c_403b6072] dp2acc.mixed.high r15.x, r28.z, r15.x, r14.w
878[6699005d_4030605d] dp2acc.mixed.high r23.y, r23.y, r12.z, r12.x
879[66d9809a_409a6083] dp2acc.mixed.high r38.z, r32.w, r44.w, r38.z
880[66990054_401f6054] dp2acc.mixed.high r21.x, r21.x, r12.z, r7.w
881[6691809b_409b6080] dp2acc.mixed.high r38.w, r32.x, r8.w, r38.w
882[66ad8096_40966086] dp2acc.mixed.high r37.z, r33.z, r22.w, r37.z
883[66d38098_00986087] dp2acc.mixed.low r38.x, r33.w, r41.w, r38.x
884[66ac009f_409f607d] dp2acc.mixed.high r39.w, r31.y, r22.x, r39.w
885[66d60097_4097606b] dp2acc.mixed.high r37.w, r26.w, r43.x, r37.w
886[668d009c_009c6001] dp2acc.mixed.low r39.x, r0.y, r6.z, r39.x
887[200cc001_00000092] mov.u32u32 r0.y, r36.z
888[669f8028_00286071] dp2acc.mixed.low r10.x, r28.y, r15.w, r10.x
889[66a70068_00686069] dp2acc.mixed.low r26.x, r26.y, r19.z, r26.x
890[66a70070_00706071] dp2acc.mixed.low r28.x, r28.y, r19.z, r28.x
891[669f003d_003d6072] dp2acc.mixed.low r15.y, r28.z, r15.z, r15.y
892[66d3003c_003c6073] dp2acc.mixed.low r15.x, r28.w, r41.z, r15.x
893[66a7005d_005d605e] dp2acc.mixed.low r23.y, r23.z, r19.z, r23.y
894[66a70054_00546055] dp2acc.mixed.low r21.x, r21.y, r19.z, r21.x
895[66ac009b_009b6081] dp2acc.mixed.low r38.w, r32.y, r22.x, r38.w
896[66d98096_00966087] dp2acc.mixed.low r37.z, r33.w, r44.w, r37.z
897[66d38098_40986087] dp2acc.mixed.high r38.x, r33.w, r41.w, r38.x
898[66ac809f_009f607e] dp2acc.mixed.low r39.w, r31.z, r22.y, r39.w
899[66918097_00976084] dp2acc.mixed.low r37.w, r33.x, r8.w, r37.w
900[6695009a_009a6001] dp2acc.mixed.low r38.z, r0.y, r10.z, r38.z
901[200cc001_00000092] mov.u32u32 r0.y, r36.z
902[200cc002_0000007f] mov.u32u32 r0.z, r31.w
903[669f803f_40286071] dp2acc.mixed.high r15.w, r28.y, r15.w, r10.x
904[66a70069_40686069] dp2acc.mixed.high r26.y, r26.y, r19.z, r26.x
905[669f003e_403d6072] dp2acc.mixed.high r15.z, r28.z, r15.z, r15.y
906[66d300a6_403c6073] dp2acc.mixed.high r41.z, r28.w, r41.z, r15.x
907[66a7005e_405d605e] dp2acc.mixed.high r23.z, r23.z, r19.z, r23.y
908[66a70055_40546055] dp2acc.mixed.high r21.y, r21.y, r19.z, r21.x
909[66ac009b_409b6081] dp2acc.mixed.high r38.w, r32.y, r22.x, r38.w
910[66d98096_40966087] dp2acc.mixed.high r37.z, r33.w, r44.w, r37.z
911[668d1098_009860a1] (ss)dp2acc.mixed.low r38.x, r40.y, r6.z, r38.x
912[66ac809f_409f607e] dp2acc.mixed.high r39.w, r31.z, r22.y, r39.w
913[66918097_40976084] dp2acc.mixed.high r37.w, r33.x, r8.w, r37.w
914[668d009c_409c6001] dp2acc.mixed.high r39.x, r0.y, r6.z, r39.x
915[66a70071_40706071] dp2acc.mixed.high r28.y, r28.y, r19.z, r28.x
916[200cc001_00000092] mov.u32u32 r0.y, r36.z
917[66a6803f_003f6072] dp2acc.mixed.low r15.w, r28.z, r19.y, r15.w
918[66a78069_0069606a] dp2acc.mixed.low r26.y, r26.z, r19.w, r26.y
919[66d6003e_003e6073] dp2acc.mixed.low r15.z, r28.w, r43.x, r15.z
920[668c80a6_00a6608a] dp2acc.mixed.low r41.z, r34.z, r6.y, r41.z
921[66a7805e_005e605f] dp2acc.mixed.low r23.z, r23.w, r19.w, r23.z
922[66a78055_00556056] dp2acc.mixed.low r21.y, r21.z, r19.w, r21.y
923[66ac809b_009b6082] dp2acc.mixed.low r38.w, r32.z, r22.y, r38.w
924[66950096_009660a1] dp2acc.mixed.low r37.z, r40.y, r10.z, r37.z
925[668d0098_409860a1] dp2acc.mixed.high r38.x, r40.y, r6.z, r38.x
926[66d6809f_009f6002] dp2acc.mixed.low r39.w, r0.z, r43.y, r39.w
927[66ac0097_00976085] dp2acc.mixed.low r37.w, r33.y, r22.x, r37.w
928[66a78071_00716072] dp2acc.mixed.low r28.y, r28.z, r19.w, r28.y
929[6695009a_409a6001] dp2acc.mixed.high r38.z, r0.y, r10.z, r38.z
930[200cc002_0000007f] mov.u32u32 r0.z, r31.w
931[200cc001_000000a2] mov.u32u32 r0.y, r40.z
932[66a6804d_403f6072] dp2acc.mixed.high r19.y, r28.z, r19.y, r15.w
933[66a7806a_4069606a] dp2acc.mixed.high r26.z, r26.z, r19.w, r26.y
934[66d600ac_403e6073] dp2acc.mixed.high r43.x, r28.w, r43.x, r15.z
935[668c8019_40a6608a] dp2acc.mixed.high r6.y, r34.z, r6.y, r41.z
936[66a7805f_405e605f] dp2acc.mixed.high r23.w, r23.w, r19.w, r23.z
937[66a78056_40556056] dp2acc.mixed.high r21.z, r21.z, r19.w, r21.y
938[66ac809b_409b6082] dp2acc.mixed.high r38.w, r32.z, r22.y, r38.w
939[66950096_409660a1] dp2acc.mixed.high r37.z, r40.y, r10.z, r37.z
940[66ac0097_40976085] dp2acc.mixed.high r37.w, r33.y, r22.x, r37.w
941[66d6809f_409f6002] dp2acc.mixed.high r39.w, r0.z, r43.y, r39.w
942[66b10098_00986001] dp2acc.mixed.low r38.x, r0.y, r24.z, r38.x
943[66a78072_40716072] dp2acc.mixed.high r28.z, r28.z, r19.w, r28.y
944[200cc002_00000083] mov.u32u32 r0.z, r32.w
945[200cc001_000000a2] mov.u32u32 r0.y, r40.z
946[66d9004d_004d6073] dp2acc.mixed.low r19.y, r28.w, r44.z, r19.y
947[66de006a_006a606b] dp2acc.mixed.low r26.z, r26.w, r47.x, r26.z
948[669180ac_00ac608a] dp2acc.mixed.low r43.x, r34.z, r8.w, r43.x
949[66a80019_0019608b] dp2acc.mixed.low r6.y, r34.w, r20.x, r6.y
950[66de005f_005f6060] dp2acc.mixed.low r23.w, r24.x, r47.x, r23.w
951[66de0056_00566057] dp2acc.mixed.low r21.z, r21.w, r47.x, r21.z
952[66ac8097_00976086] dp2acc.mixed.low r37.w, r33.z, r22.y, r37.w
953[66de0072_00726073] dp2acc.mixed.low r28.z, r28.w, r47.x, r28.z
954[66d6809b_009b6002] dp2acc.mixed.low r38.w, r0.z, r43.y, r38.w
955[66b60096_00966001] dp2acc.mixed.low r37.z, r0.y, r27.x, r37.z
956[200cc002_00000083] mov.u32u32 r0.z, r32.w
957[200cc001_000000a2] mov.u32u32 r0.y, r40.z
958[66d900b2_404d6073] dp2acc.mixed.high r44.z, r28.w, r44.z, r19.y
959[66de006b_406a606b] dp2acc.mixed.high r26.w, r26.w, r47.x, r26.z
960[66918023_40ac608a] dp2acc.mixed.high r8.w, r34.z, r8.w, r43.x
961[c04600a9_04ae0061] ldl.u32 r42.y, l[r46.x+48], 4
962[66a80050_4019608b] dp2acc.mixed.high r20.x, r34.w, r20.x, r6.y
963[66de0060_405f6060] dp2acc.mixed.high r24.x, r24.x, r47.x, r23.w
964[66de0057_40566057] dp2acc.mixed.high r21.w, r21.w, r47.x, r21.z
965[66ac8097_40976086] dp2acc.mixed.high r37.w, r33.z, r22.y, r37.w
966[66d6809b_409b6002] dp2acc.mixed.high r38.w, r0.z, r43.y, r38.w
967[66b10098_40986001] dp2acc.mixed.high r38.x, r0.y, r24.z, r38.x
968[66de0073_40726073] dp2acc.mixed.high r28.w, r28.w, r47.x, r28.z
969[200cc002_00000087] mov.u32u32 r0.z, r33.w
970[200cc001_000000a2] mov.u32u32 r0.y, r40.z
971[669480b2_00b2608a] dp2acc.mixed.low r44.z, r34.z, r10.y, r44.z
972[6699806b_006b6084] dp2acc.mixed.low r26.w, r33.x, r12.w, r26.w
973[66ac0023_0023608b] dp2acc.mixed.low r8.w, r34.w, r22.x, r8.w
974[66a88050_0050608c] dp2acc.mixed.low r20.x, r35.x, r20.y, r20.x
975[66998060_00606080] dp2acc.mixed.low r24.x, r32.x, r12.w, r24.x
976[66998057_0057607c] dp2acc.mixed.low r21.w, r31.x, r12.w, r21.w
977[66b18098_009860a3] dp2acc.mixed.low r38.x, r40.w, r24.w, r38.x
978[66998073_0073608a] dp2acc.mixed.low r28.w, r34.z, r12.w, r28.w
979[66d68097_00976002] dp2acc.mixed.low r37.w, r0.z, r43.y, r37.w
980[66b60096_40966001] dp2acc.mixed.high r37.z, r0.y, r27.x, r37.z
981[200cc002_00000087] mov.u32u32 r0.z, r33.w
982[66948029_40b2608a] dp2acc.mixed.high r10.y, r34.z, r10.y, r44.z
983[66998084_406b6084] dp2acc.mixed.high r33.x, r33.x, r12.w, r26.w
984[66ac0058_4023608b] dp2acc.mixed.high r22.x, r34.w, r22.x, r8.w
985[66a88051_4050608c] dp2acc.mixed.high r20.y, r35.x, r20.y, r20.x
986[66998080_40606080] dp2acc.mixed.high r32.x, r32.x, r12.w, r24.x
987[6699807c_4057607c] dp2acc.mixed.high r31.x, r31.x, r12.w, r21.w
988[66b18098_409860a3] dp2acc.mixed.high r38.x, r40.w, r24.w, r38.x
989[66b68096_009660a3] dp2acc.mixed.low r37.z, r40.w, r27.y, r37.z
990[200cc001_000000a4] mov.u32u32 r0.y, r41.x
991[66d68097_40976002] dp2acc.mixed.high r37.w, r0.z, r43.y, r37.w
992[6699808a_4073608a] dp2acc.mixed.high r34.z, r34.z, r12.w, r28.w
993[200cc002_0000008d] mov.u32u32 r0.z, r35.y
994[66ad0029_0029608b] dp2acc.mixed.low r10.y, r34.w, r22.z, r10.y
995[66ae0084_00846085] dp2acc.mixed.low r33.x, r33.y, r23.x, r33.x
996[66ac8058_0058608c] dp2acc.mixed.low r22.x, r35.x, r22.y, r22.x
997[66ae0080_00806081] dp2acc.mixed.low r32.x, r32.y, r23.x, r32.x
998[66ae007c_007c607d] dp2acc.mixed.low r31.x, r31.y, r23.x, r31.x
999[66b68096_409660a3] dp2acc.mixed.high r37.z, r40.w, r27.y, r37.z
1000[66d40098_00986001] dp2acc.mixed.low r38.x, r0.y, r42.x, r38.x
1001[66ae008a_008a608b] dp2acc.mixed.low r34.z, r34.w, r23.x, r34.z
1002[66d38051_00516002] dp2acc.mixed.low r20.y, r0.z, r41.w, r20.y
1003[200cc001_000000a4] mov.u32u32 r0.y, r41.x
1004[200cc002_0000008d] mov.u32u32 r0.z, r35.y
1005[66ad005a_4029608b] dp2acc.mixed.high r22.z, r34.w, r22.z, r10.y
1006[66ae0085_40846085] dp2acc.mixed.high r33.y, r33.y, r23.x, r33.x
1007[66ac8059_4058608c] dp2acc.mixed.high r22.y, r35.x, r22.y, r22.x
1008[66ae0081_40806081] dp2acc.mixed.high r32.y, r32.y, r23.x, r32.x
1009[66ae007d_407c607d] dp2acc.mixed.high r31.y, r31.y, r23.x, r31.x
1010[66da0096_00966001] dp2acc.mixed.low r37.z, r0.y, r45.x, r37.z
1011[66d380a7_40516002] dp2acc.mixed.high r41.w, r0.z, r41.w, r20.y
1012[66ae008b_408a608b] dp2acc.mixed.high r34.w, r34.w, r23.x, r34.z
1013[200cc001_000000a4] mov.u32u32 r0.y, r41.x
1014[200cc002_0000008d] mov.u32u32 r0.z, r35.y
1015[66ad805a_005a608c] dp2acc.mixed.low r22.z, r35.x, r22.w, r22.z
1016[66b08085_00856086] dp2acc.mixed.low r33.y, r33.z, r24.y, r33.y
1017[66b08081_00816082] dp2acc.mixed.low r32.y, r32.z, r24.y, r32.y
1018[66b0807d_007d607e] dp2acc.mixed.low r31.y, r31.z, r24.y, r31.y
1019[668d10a7_00a760a9] (ss)dp2acc.mixed.low r41.w, r42.y, r6.z, r41.w
1020[66b0808b_008b608c] dp2acc.mixed.low r34.w, r35.x, r24.y, r34.w
1021[66d40098_40986001] dp2acc.mixed.high r38.x, r0.y, r42.x, r38.x
1022[66d68059_00596002] dp2acc.mixed.low r22.y, r0.z, r43.y, r22.y
1023[200cc001_000000a4] mov.u32u32 r0.y, r41.x
1024[200cc002_0000008d] mov.u32u32 r0.z, r35.y
1025[66ad805b_405a608c] dp2acc.mixed.high r22.w, r35.x, r22.w, r22.z
1026[66b08086_40856086] dp2acc.mixed.high r33.z, r33.z, r24.y, r33.y
1027[66b08082_40816082] dp2acc.mixed.high r32.z, r32.z, r24.y, r32.y
1028[66b0807e_407d607e] dp2acc.mixed.high r31.z, r31.z, r24.y, r31.y
1029[668d001a_40a760a9] dp2acc.mixed.high r6.z, r42.y, r6.z, r41.w
1030[66da0096_40966001] dp2acc.mixed.high r37.z, r0.y, r45.x, r37.z
1031[66d680ad_40596002] dp2acc.mixed.high r43.y, r0.z, r43.y, r22.y
1032[66b0808c_408b608c] dp2acc.mixed.high r35.x, r35.x, r24.y, r34.w
1033[200cc001_000000aa] mov.u32u32 r0.y, r42.z
1034[200cc002_0000008d] mov.u32u32 r0.z, r35.y
1035[66b100a0_00a0608f] dp2acc.mixed.low r40.x, r35.w, r24.z, r40.x
1036[66b1009c_009c6093] dp2acc.mixed.low r39.x, r36.w, r24.z, r39.x
1037[6692009f_009f608e] dp2acc.mixed.low r39.w, r35.z, r9.x, r39.w
1038[6692009b_009b6092] dp2acc.mixed.low r38.w, r36.z, r9.x, r38.w
1039[66920097_009760a1] dp2acc.mixed.low r37.w, r40.y, r9.x, r37.w
1040[66de8086_00866087] dp2acc.mixed.low r33.z, r33.w, r47.y, r33.z
1041[66de8082_00826083] dp2acc.mixed.low r32.z, r32.w, r47.y, r32.z
1042[66de807e_007e607f] dp2acc.mixed.low r31.z, r31.w, r47.y, r31.z
1043[669200ad_00ad60a9] dp2acc.mixed.low r43.y, r42.y, r9.x, r43.y
1044[66de808c_008c608d] dp2acc.mixed.low r35.x, r35.y, r47.y, r35.x
1045[66b1001a_001a6001] dp2acc.mixed.low r6.z, r0.y, r24.z, r6.z
1046[66d9805b_005b6002] dp2acc.mixed.low r22.w, r0.z, r44.w, r22.w
1047[200cc001_000000aa] mov.u32u32 r0.y, r42.z
1048[200cc002_0000008d] mov.u32u32 r0.z, r35.y
1049[66b100a0_40a0608f] dp2acc.mixed.high r40.x, r35.w, r24.z, r40.x
1050[66b1009c_409c6093] dp2acc.mixed.high r39.x, r36.w, r24.z, r39.x
1051[6692009f_409f608e] dp2acc.mixed.high r39.w, r35.z, r9.x, r39.w
1052[6692009b_409b6092] dp2acc.mixed.high r38.w, r36.z, r9.x, r38.w
1053[66920097_409760a1] dp2acc.mixed.high r37.w, r40.y, r9.x, r37.w
1054[66de8087_40866087] dp2acc.mixed.high r33.w, r33.w, r47.y, r33.z
1055[66de8083_40826083] dp2acc.mixed.high r32.w, r32.w, r47.y, r32.z
1056[66de807f_407e607f] dp2acc.mixed.high r31.w, r31.w, r47.y, r31.z
1057[66d980b3_405b6002] dp2acc.mixed.high r44.w, r0.z, r44.w, r22.w
1058[66de808d_408c608d] dp2acc.mixed.high r35.y, r35.y, r47.y, r35.x
1059[66b10062_401a6001] dp2acc.mixed.high r24.z, r0.y, r24.z, r6.z
1060[66920024_40ad60a9] dp2acc.mixed.high r9.x, r42.y, r9.x, r43.y
1061[200cc001_000000aa] mov.u32u32 r0.y, r42.z
1062[66b2009f_009f608f] dp2acc.mixed.low r39.w, r35.w, r25.x, r39.w
1063[66b2009b_009b6093] dp2acc.mixed.low r38.w, r36.w, r25.x, r38.w
1064[66b20097_009760a2] dp2acc.mixed.low r37.w, r40.z, r25.x, r37.w
1065[669a0087_008760a1] dp2acc.mixed.low r33.w, r40.y, r13.x, r33.w
1066[669a0083_00836092] dp2acc.mixed.low r32.w, r36.z, r13.x, r32.w
1067[669a007f_007f608e] dp2acc.mixed.low r31.w, r35.z, r13.x, r31.w
1068[669500b3_00b360a9] dp2acc.mixed.low r44.w, r42.y, r10.z, r44.w
1069[669a008d_008d60a9] dp2acc.mixed.low r35.y, r42.y, r13.x, r35.y
1070[66b20024_00246001] dp2acc.mixed.low r9.x, r0.y, r25.x, r9.x
1071[200cc001_000000aa] mov.u32u32 r0.y, r42.z
1072[66b2009f_409f608f] dp2acc.mixed.high r39.w, r35.w, r25.x, r39.w
1073[66b2009b_409b6093] dp2acc.mixed.high r38.w, r36.w, r25.x, r38.w
1074[66b20097_409760a2] dp2acc.mixed.high r37.w, r40.z, r25.x, r37.w
1075[669a00a1_408760a1] dp2acc.mixed.high r40.y, r40.y, r13.x, r33.w
1076[669a0092_40836092] dp2acc.mixed.high r36.z, r36.z, r13.x, r32.w
1077[669a008e_407f608e] dp2acc.mixed.high r35.z, r35.z, r13.x, r31.w
1078[6695002a_40b360a9] dp2acc.mixed.high r10.z, r42.y, r10.z, r44.w
1079[66b20064_40246001] dp2acc.mixed.high r25.x, r0.y, r25.x, r9.x
1080[669a00a9_408d60a9] dp2acc.mixed.high r42.y, r42.y, r13.x, r35.y
1081[200cc001_000000aa] mov.u32u32 r0.y, r42.z
1082[66b6009e_009e608f] dp2acc.mixed.low r39.z, r35.w, r27.x, r39.z
1083[66b6009a_009a6093] dp2acc.mixed.low r38.z, r36.w, r27.x, r38.z
1084[66b700a1_00a160a2] dp2acc.mixed.low r40.y, r40.z, r27.z, r40.y
1085[66b70092_00926093] dp2acc.mixed.low r36.z, r36.w, r27.z, r36.z
1086[66b7008e_008e608f] dp2acc.mixed.low r35.z, r35.w, r27.z, r35.z
1087[66b700a9_00a960aa] dp2acc.mixed.low r42.y, r42.z, r27.z, r42.y
1088[66b6002a_002a6001] dp2acc.mixed.low r10.z, r0.y, r27.x, r10.z
1089[200cc001_000000aa] mov.u32u32 r0.y, r42.z
1090[200cc002_000000a3] mov.u32u32 r0.z, r40.w
1091[66b6009e_409e608f] dp2acc.mixed.high r39.z, r35.w, r27.x, r39.z
1092[66b6009a_409a6093] dp2acc.mixed.high r38.z, r36.w, r27.x, r38.z
1093[66b700a2_40a160a2] dp2acc.mixed.high r40.z, r40.z, r27.z, r40.y
1094[66b700aa_40a960aa] dp2acc.mixed.high r42.z, r42.z, r27.z, r42.y
1095[66b7008f_408e608f] dp2acc.mixed.high r35.w, r35.w, r27.z, r35.z
1096[66b70093_40926093] dp2acc.mixed.high r36.w, r36.w, r27.z, r36.z
1097[66b6006c_402a6001] dp2acc.mixed.high r27.x, r0.y, r27.x, r10.z
1098[66b180a0_00a06090] dp2acc.mixed.low r40.x, r36.x, r24.w, r40.x
1099[66b1809c_009c6094] dp2acc.mixed.low r39.x, r37.x, r24.w, r39.x
1100[66b18062_006260ab] dp2acc.mixed.low r24.z, r42.w, r24.w, r24.z
1101[66b3809f_009f6090] dp2acc.mixed.low r39.w, r36.x, r25.w, r39.w
1102[66b3809b_009b6094] dp2acc.mixed.low r38.w, r37.x, r25.w, r38.w
1103[66b38064_006460ab] dp2acc.mixed.low r25.x, r42.w, r25.w, r25.x
1104[66b38097_00976002] dp2acc.mixed.low r37.w, r0.z, r25.w, r37.w
1105[66b6809e_009e6090] dp2acc.mixed.low r39.z, r36.x, r27.y, r39.z
1106[66b6809a_009a6094] dp2acc.mixed.low r38.z, r37.x, r27.y, r38.z
1107[66b780a2_00a260a3] dp2acc.mixed.low r40.z, r40.w, r27.w, r40.z
1108[66b780aa_00aa60ab] dp2acc.mixed.low r42.z, r42.w, r27.w, r42.z
1109[66b7808f_008f6090] dp2acc.mixed.low r35.w, r36.x, r27.w, r35.w
1110[66b78093_00936094] dp2acc.mixed.low r36.w, r37.x, r27.w, r36.w
1111[66b6806c_006c60ab] dp2acc.mixed.low r27.x, r42.w, r27.y, r27.x
1112[200cc002_000000a3] mov.u32u32 r0.z, r40.w
1113[66b180a0_40a06090] dp2acc.mixed.high r40.x, r36.x, r24.w, r40.x
1114[66b1809c_409c6094] dp2acc.mixed.high r39.x, r37.x, r24.w, r39.x
1115[66b3809f_409f6090] dp2acc.mixed.high r39.w, r36.x, r25.w, r39.w
1116[66b3809b_409b6094] dp2acc.mixed.high r38.w, r37.x, r25.w, r38.w
1117[66b6809e_409e6090] dp2acc.mixed.high r39.z, r36.x, r27.y, r39.z
1118[66b6809a_409a6094] dp2acc.mixed.high r38.z, r37.x, r27.y, r38.z
1119[66b38097_40976002] dp2acc.mixed.high r37.w, r0.z, r25.w, r37.w
1120[66b780a3_40a260a3] dp2acc.mixed.high r40.w, r40.w, r27.w, r40.z
1121[66b18063_406260ab] dp2acc.mixed.high r24.w, r42.w, r24.w, r24.z
1122[66b78090_408f6090] dp2acc.mixed.high r36.x, r36.x, r27.w, r35.w
1123[66b78094_40936094] dp2acc.mixed.high r37.x, r37.x, r27.w, r36.w
1124[66b6806d_406c60ab] dp2acc.mixed.high r27.y, r42.w, r27.y, r27.x
1125[66b38067_406460ab] dp2acc.mixed.high r25.w, r42.w, r25.w, r25.x
1126[66b780ab_40aa60ab] dp2acc.mixed.high r42.w, r42.w, r27.w, r42.z
1127[66d400a0_00a06091] dp2acc.mixed.low r40.x, r36.y, r42.x, r40.x
1128[66d4009c_009c6095] dp2acc.mixed.low r39.x, r37.y, r42.x, r39.x
1129[66d7009f_009f6091] dp2acc.mixed.low r39.w, r36.y, r43.z, r39.w
1130[66d7009b_009b6095] dp2acc.mixed.low r38.w, r37.y, r43.z, r38.w
1131[66da009e_009e6091] dp2acc.mixed.low r39.z, r36.y, r45.x, r39.z
1132[66da009a_009a6095] dp2acc.mixed.low r38.z, r37.y, r45.x, r38.z
1133[66d70097_009760a4] dp2acc.mixed.low r37.w, r41.x, r43.z, r37.w
1134[66df00a3_00a360a4] dp2acc.mixed.low r40.w, r41.x, r47.z, r40.w
1135[66d40063_006360ac] dp2acc.mixed.low r24.w, r43.x, r42.x, r24.w
1136[66df0090_00906091] dp2acc.mixed.low r36.x, r36.y, r47.z, r36.x
1137[66df0094_00946095] dp2acc.mixed.low r37.x, r37.y, r47.z, r37.x
1138[66da006d_006d60ac] dp2acc.mixed.low r27.y, r43.x, r45.x, r27.y
1139[66d70067_006760ac] dp2acc.mixed.low r25.w, r43.x, r43.z, r25.w
1140[66df00ab_00ab60ac] dp2acc.mixed.low r42.w, r43.x, r47.z, r42.w
1141[66d400a0_40a06091] dp2acc.mixed.high r40.x, r36.y, r42.x, r40.x
1142[66d4009c_409c6095] dp2acc.mixed.high r39.x, r37.y, r42.x, r39.x
1143[66d7009f_409f6091] dp2acc.mixed.high r39.w, r36.y, r43.z, r39.w
1144[66d7009b_409b6095] dp2acc.mixed.high r38.w, r37.y, r43.z, r38.w
1145[66da009e_409e6091] dp2acc.mixed.high r39.z, r36.y, r45.x, r39.z
1146[66da009a_409a6095] dp2acc.mixed.high r38.z, r37.y, r45.x, r38.z
1147[66d70097_409760a4] dp2acc.mixed.high r37.w, r41.x, r43.z, r37.w
1148[66df009d_40906091] dp2acc.mixed.high r39.y, r36.y, r47.z, r36.x
1149[66df0099_40946095] dp2acc.mixed.high r38.y, r37.y, r47.z, r37.x
1150[66da0092_406d60ac] dp2acc.mixed.high r36.z, r43.x, r45.x, r27.y
1151[66d70093_406760ac] dp2acc.mixed.high r36.w, r43.x, r43.z, r25.w
1152[66df0091_40ab60ac] dp2acc.mixed.high r36.y, r43.x, r47.z, r42.w
1153[66df0095_40a360a4] dp2acc.mixed.high r37.y, r41.x, r47.z, r40.w
1154[66d40094_406360ac] dp2acc.mixed.high r37.x, r43.x, r42.x, r24.w
1155[00a00000_00000002] br p0.y, #l1157
1156[01000000_fffffd42] jump #l454
1157[425000a0_005300a0] l1157:
1157[425000a0_005300a0] sub.u r40.x, r40.x, r20.w
1158[4250009f_0053009f] sub.u r39.w, r39.w, r20.w
1159[4250009e_0053009e] sub.u r39.z, r39.z, r20.w
1160[4250009d_0053009d] sub.u r39.y, r39.y, r20.w
1161[4250009c_0066009c] sub.u r39.x, r39.x, r25.z
1162[4250009b_0066009b] sub.u r38.w, r38.w, r25.z
1163[4250009a_0066009a] sub.u r38.z, r38.z, r25.z
1164[42500099_00660099] sub.u r38.y, r38.y, r25.z
1165[42500098_00770098] sub.u r38.x, r38.x, r29.w
1166[42500097_00770097] sub.u r37.w, r37.w, r29.w
1167[42500096_00770096] sub.u r37.z, r37.z, r29.w
1168[42500095_00770095] sub.u r37.y, r37.y, r29.w
1169[42500094_00890094] sub.u r37.x, r37.x, r34.y
1170[42500093_00890093] sub.u r36.w, r36.w, r34.y
1171[42500092_00890092] sub.u r36.z, r36.z, r34.y
1172[42500091_00890091] sub.u r36.y, r36.y, r34.y
1173[40700bad_00520045] (rpt3)mul.f r43.y, (r)r17.y, r20.z
1174[40700bb1_00650045] (rpt3)mul.f r44.y, (r)r17.y, r25.y
1175[40700bb5_007b0045] (rpt3)mul.f r45.y, (r)r17.y, r30.w
1176[201440a0_000000a0] cov.s32f32 r40.x, r40.x
1177[2014409f_0000009f] cov.s32f32 r39.w, r39.w
1178[2014409e_0000009e] cov.s32f32 r39.z, r39.z
1179[2014409d_0000009d] cov.s32f32 r39.y, r39.y
1180[2014409c_0000009c] cov.s32f32 r39.x, r39.x
1181[2014409b_0000009b] cov.s32f32 r38.w, r38.w
1182[2014409a_0000009a] cov.s32f32 r38.z, r38.z
1183[20144099_00000099] cov.s32f32 r38.y, r38.y
1184[20144098_00000098] cov.s32f32 r38.x, r38.x
1185[20144097_00000097] cov.s32f32 r37.w, r37.w
1186[20144096_00000096] cov.s32f32 r37.z, r37.z
1187[20144095_00000095] cov.s32f32 r37.y, r37.y
1188[20144094_00000094] cov.s32f32 r37.x, r37.x
1189[20144093_00000093] cov.s32f32 r36.w, r36.w
1190[20144092_00000092] cov.s32f32 r36.z, r36.z
1191[20144091_00000091] cov.s32f32 r36.y, r36.y
1192[40700b45_00880045] (rpt3)mul.f r17.y, (r)r17.y, r34.x
1193[63d68016_001600a0] mad.f32 r5.z, r40.x, r43.y, r5.z
1194[63d70012_0012009f] mad.f32 r4.z, r39.w, r43.z, r4.z
1195[63d7800e_000e009e] mad.f32 r3.z, r39.z, r43.w, r3.z
1196[63d8000a_000a009d] mad.f32 r2.z, r39.y, r44.x, r2.z
1197[63d88015_0015009c] mad.f32 r5.y, r39.x, r44.y, r5.y
1198[63d90011_0011009b] mad.f32 r4.y, r38.w, r44.z, r4.y
1199[63d9800d_000d009a] mad.f32 r3.y, r38.z, r44.w, r3.y
1200[63da0009_00090099] mad.f32 r2.y, r38.y, r45.x, r2.y
1201[63da8014_00140098] mad.f32 r5.x, r38.x, r45.y, r5.x
1202[63db0010_00100097] mad.f32 r4.x, r37.w, r45.z, r4.x
1203[63db800c_000c0096] mad.f32 r3.x, r37.z, r45.w, r3.x
1204[63dc0008_00080095] mad.f32 r2.x, r37.y, r46.x, r2.x
1205[63a28013_00130094] mad.f32 r4.w, r37.x, r17.y, r4.w
1206[63a3000f_000f0093] mad.f32 r3.w, r36.w, r17.z, r3.w
1207[63a3800b_000b0092] mad.f32 r2.w, r36.z, r17.w, r2.w
1208[63a40007_00070091] mad.f32 r1.w, r36.y, r18.x, r1.w
1209[01000000_fffffc16] jump #l207
1210[4a1000c6_201000c6] l1210:
1210[4a1000c6_201000c6] (jp)add.u r49.z, r49.z, 16
1211[01000000_fffffb69] jump #l36
1212[06820000_00000000] l1212:
1212[06820000_00000000] predt
1213[46f000d3_2010100a] shr.b r52.w, c2.z, 16
1214[465000d4_100a00c1] mull.u r53.x, r48.y, c2.z
1215[46f000d5_201000c1] shr.b r53.y, r48.y, 16
1216[465000d3_00d300c1] mull.u r52.w, r48.y, r52.w
1217[465000d5_00d5100a] mull.u r53.y, c2.z, r53.y
1218[46d000d3_201000d3] shl.b r52.w, r52.w, 16
1219[46d000d5_201000d5] shl.b r53.y, r53.y, 16
1220[421000d3_00d400d3] add.u r52.w, r52.w, r53.x
1221[421000d5_00d300d5] add.u r53.y, r53.y, r52.w
1222[46d000b9_20020004] shl.b r46.y, r1.x, 2
1223[202cc0ba_00000004] mov.u32u32 r46.z, c1.x
1224[202cc0bb_00000005] mov.u32u32 r46.w, c1.y
1225[00000000_00000000] nop
1226[421818b9_00b900d5] (ss)(nop3) add.u r46.y, r53.y, r46.y
1227[00000200_00000000] (rpt2)nop
1228[c0d775b9_0180002c] stg.a.u32 g[r46.z+(r46.y<<2)], r5.z, 1
1229[07820000_00000000] prede
1230[00000600_00000000] (rpt6)nop
1231[421000bc_20010005] add.u r47.x, r1.y, 1
1232[421000bd_20020005] add.u r47.y, r1.y, 2
1233[421008be_20030005] (nop1) add.u r47.z, r1.y, 3
1234[42904900_100800bc] (rpt1)cmps.u.lt hr0.x, (r)r47.x, c2.x
1235[429000fa_100800be] cmps.u.lt p0.z, r47.z, c2.x
1236[42904002_100800be] cmps.u.lt hr0.z, r47.z, c2.x
1237[438808f8_0000000c] (nop3) and.b p0.x, hr3.x, hr0.x
1238[00000200_00000000] (rpt2)nop
1239[06820000_00000000] predt
1240[46f000d6_2010100a] shr.b r53.z, c2.z, 16
1241[465000d7_100a00c1] mull.u r53.w, r48.y, c2.z
1242[46f000d8_201000c1] shr.b r54.x, r48.y, 16
1243[465000d6_00d600c1] mull.u r53.z, r48.y, r53.z
1244[465000d8_00d8100a] mull.u r54.x, c2.z, r54.x
1245[46d000d6_201000d6] shl.b r53.z, r53.z, 16
1246[46d000d8_201000d8] shl.b r54.x, r54.x, 16
1247[421000d6_00d700d6] add.u r53.z, r53.z, r53.w
1248[421000d8_00d600d8] add.u r54.x, r54.x, r53.z
1249[421000d8_200100d8] add.u r54.x, r54.x, 1
1250[46d00002_20020004] shl.b r0.z, r1.x, 2
1251[202cc017_00000005] mov.u32u32 r5.w, c1.y
1252[202cd016_00000004] (ss)mov.u32u32 r5.z, c1.x
1253[00000000_00000000] nop
1254[42180802_000200d8] (nop3) add.u r0.z, r54.x, r0.z
1255[00000200_00000000] (rpt2)nop
1256[c0d62d02_01800024] stg.a.u32 g[r5.z+(r0.z<<2)], r4.z, 1
1257[07820000_00000000] prede
1258[00000600_00000000] (rpt6)nop
1259[438808f8_0001000c] (nop3) and.b p0.x, hr3.x, hr0.y
1260[00000200_00000000] (rpt2)nop
1261[06820000_00000000] predt
1262[46f000d9_2010100a] shr.b r54.y, c2.z, 16
1263[465000da_100a00c1] mull.u r54.z, r48.y, c2.z
1264[46f000db_201000c1] shr.b r54.w, r48.y, 16
1265[465000d9_00d900c1] mull.u r54.y, r48.y, r54.y
1266[465000db_00db100a] mull.u r54.w, c2.z, r54.w
1267[46d000d9_201000d9] shl.b r54.y, r54.y, 16
1268[46d000db_201000db] shl.b r54.w, r54.w, 16
1269[421000d9_00da00d9] add.u r54.y, r54.y, r54.z
1270[421000db_00d900db] add.u r54.w, r54.w, r54.y
1271[421000db_200200db] add.u r54.w, r54.w, 2
1272[46d00018_20020004] shl.b r6.x, r1.x, 2
1273[202cc019_00000004] mov.u32u32 r6.y, c1.x
1274[202cc01a_00000005] mov.u32u32 r6.z, c1.y
1275[00000000_00000000] nop
1276[42181818_001800db] (ss)(nop3) add.u r6.x, r54.w, r6.x
1277[00000200_00000000] (rpt2)nop
1278[c0d63318_0180001c] stg.a.u32 g[r6.y+(r6.x<<2)], r3.z, 1
1279[07820000_00000000] prede
1280[00000600_00000000] (rpt6)nop
1281[438808f8_0002000c] (nop3) and.b p0.x, hr3.x, hr0.z
1282[00000200_00000000] (rpt2)nop
1283[06820000_00000000] predt
1284[46f000dc_2010100a] shr.b r55.x, c2.z, 16
1285[465000dd_100a00c1] mull.u r55.y, r48.y, c2.z
1286[46f000de_201000c1] shr.b r55.z, r48.y, 16
1287[465000dc_00dc00c1] mull.u r55.x, r48.y, r55.x
1288[465000de_00de100a] mull.u r55.z, c2.z, r55.z
1289[46d000dc_201000dc] shl.b r55.x, r55.x, 16
1290[46d000de_201000de] shl.b r55.z, r55.z, 16
1291[421000dc_00dd00dc] add.u r55.x, r55.x, r55.y
1292[421000de_00dc00de] add.u r55.z, r55.z, r55.x
1293[421000de_200300de] add.u r55.z, r55.z, 3
1294[46d0001b_20020004] shl.b r6.w, r1.x, 2
1295[202cc01c_00000004] mov.u32u32 r7.x, c1.x
1296[202cc01d_00000005] mov.u32u32 r7.y, c1.y
1297[00000000_00000000] nop
1298[4218181b_001b00de] (ss)(nop3) add.u r6.w, r55.z, r6.w
1299[00000200_00000000] (rpt2)nop
1300[c0d6391b_01800014] stg.a.u32 g[r7.x+(r6.w<<2)], r2.z, 1
1301[07820000_00000000] prede
1302[00000600_00000000] (rpt6)nop
1303[421000c2_200100c1] add.u r48.z, r48.y, 1
1304[421000c3_200200c1] add.u r48.w, r48.y, 2
1305[421000c4_200300c1] add.u r49.x, r48.y, 3
1306[42904aca_100900c2] (rpt2)cmps.u.lt hr50.z, (r)r48.z, c2.y
1307[438010f8_000c00ca] (ss)and.b p0.x, hr50.z, hr3.x
1308[43800a3c_000c00ca] (rpt2)and.b hr15.x, (r)hr50.z, hr3.x
1309[00000200_00000000] (rpt2)nop
1310[06820000_00000000] predt
1311[46f000c7_2010100a] shr.b r49.w, c2.z, 16
1312[465000c8_100a00c2] mull.u r50.x, r48.z, c2.z
1313[46f000c9_201000c2] shr.b r50.y, r48.z, 16
1314[465000c7_00c700c2] mull.u r49.w, r48.z, r49.w
1315[465000c9_00c9100a] mull.u r50.y, c2.z, r50.y
1316[46d000c7_201000c7] shl.b r49.w, r49.w, 16
1317[46d000c9_201000c9] shl.b r50.y, r50.y, 16
1318[421000c7_00c800c7] add.u r49.w, r49.w, r50.x
1319[421000c9_00c700c9] add.u r50.y, r50.y, r49.w
1320[46d00020_20020004] shl.b r8.x, r1.x, 2
1321[202cc021_00000004] mov.u32u32 r8.y, c1.x
1322[202cc022_00000005] mov.u32u32 r8.z, c1.y
1323[00000000_00000000] nop
1324[42181820_002000c9] (ss)(nop3) add.u r8.x, r50.y, r8.x
1325[00000200_00000000] (rpt2)nop
1326[c0d64320_0180002a] stg.a.u32 g[r8.y+(r8.x<<2)], r5.y, 1
1327[07820000_00000000] prede
1328[00000600_00000000] (rpt6)nop
1329[438808f8_0000003c] (nop3) and.b p0.x, hr15.x, hr0.x
1330[00000200_00000000] (rpt2)nop
1331[06820000_00000000] predt
1332[46f000ca_2010100a] shr.b r50.z, c2.z, 16
1333[465000cb_100a00c2] mull.u r50.w, r48.z, c2.z
1334[46f000cc_201000c2] shr.b r51.x, r48.z, 16
1335[465000ca_00ca00c2] mull.u r50.z, r48.z, r50.z
1336[465000cc_00cc100a] mull.u r51.x, c2.z, r51.x
1337[46d000ca_201000ca] shl.b r50.z, r50.z, 16
1338[46d000cc_201000cc] shl.b r51.x, r51.x, 16
1339[421000ca_00cb00ca] add.u r50.z, r50.z, r50.w
1340[421000cc_00ca00cc] add.u r51.x, r51.x, r50.z
1341[421000cc_200100cc] add.u r51.x, r51.x, 1
1342[46d00023_20020004] shl.b r8.w, r1.x, 2
1343[202cc024_00000004] mov.u32u32 r9.x, c1.x
1344[202cc025_00000005] mov.u32u32 r9.y, c1.y
1345[00000000_00000000] nop
1346[42181823_002300cc] (ss)(nop3) add.u r8.w, r51.x, r8.w
1347[00000200_00000000] (rpt2)nop
1348[c0d64923_01800022] stg.a.u32 g[r9.x+(r8.w<<2)], r4.y, 1
1349[07820000_00000000] prede
1350[00000600_00000000] (rpt6)nop
1351[438808f8_0001003c] (nop3) and.b p0.x, hr15.x, hr0.y
1352[00000200_00000000] (rpt2)nop
1353[06820000_00000000] predt
1354[46f000cd_2010100a] shr.b r51.y, c2.z, 16
1355[465000ce_100a00c2] mull.u r51.z, r48.z, c2.z
1356[46f000cf_201000c2] shr.b r51.w, r48.z, 16
1357[465000cd_00cd00c2] mull.u r51.y, r48.z, r51.y
1358[465000cf_00cf100a] mull.u r51.w, c2.z, r51.w
1359[46d000cd_201000cd] shl.b r51.y, r51.y, 16
1360[46d000cf_201000cf] shl.b r51.w, r51.w, 16
1361[421000cd_00ce00cd] add.u r51.y, r51.y, r51.z
1362[421000cf_00cd00cf] add.u r51.w, r51.w, r51.y
1363[421000cf_200200cf] add.u r51.w, r51.w, 2
1364[46d00026_20020004] shl.b r9.z, r1.x, 2
1365[202cc027_00000004] mov.u32u32 r9.w, c1.x
1366[202cc028_00000005] mov.u32u32 r10.x, c1.y
1367[00000000_00000000] nop
1368[42181826_002600cf] (ss)(nop3) add.u r9.z, r51.w, r9.z
1369[00000200_00000000] (rpt2)nop
1370[c0d64f26_0180001a] stg.a.u32 g[r9.w+(r9.z<<2)], r3.y, 1
1371[07820000_00000000] prede
1372[00000600_00000000] (rpt6)nop
1373[438808f8_0002003c] (nop3) and.b p0.x, hr15.x, hr0.z
1374[00000200_00000000] (rpt2)nop
1375[06820000_00000000] predt
1376[46f000d0_2010100a] shr.b r52.x, c2.z, 16
1377[465000d1_100a00c2] mull.u r52.y, r48.z, c2.z
1378[465000d0_00d000c2] mull.u r52.x, r48.z, r52.x
1379[46d000d0_201000d0] shl.b r52.x, r52.x, 16
1380[46f000c2_201000c2] shr.b r48.z, r48.z, 16
1381[421000d0_00d100d0] add.u r52.x, r52.x, r52.y
1382[465000c2_00c2100a] mull.u r48.z, c2.z, r48.z
1383[46d000c2_201000c2] shl.b r48.z, r48.z, 16
1384[421000c2_00d000c2] add.u r48.z, r48.z, r52.x
1385[421000c2_200300c2] add.u r48.z, r48.z, 3
1386[46d00029_20020004] shl.b r10.y, r1.x, 2
1387[202cc02a_00000004] mov.u32u32 r10.z, c1.x
1388[202cc02b_00000005] mov.u32u32 r10.w, c1.y
1389[00000000_00000000] nop
1390[42181829_002900c2] (ss)(nop3) add.u r10.y, r48.z, r10.y
1391[00000200_00000000] (rpt2)nop
1392[c0d65529_01800012] stg.a.u32 g[r10.z+(r10.y<<2)], r2.y, 1
1393[07820000_00000000] prede
1394[00000600_00000000] (rpt6)nop
1395[438808f8_000c00cb] (nop3) and.b p0.x, hr50.w, hr3.x
1396[00000200_00000000] (rpt2)nop
1397[06820000_00000000] predt
1398[46f000d2_2010100a] shr.b r52.z, c2.z, 16
1399[465000d3_100a00c3] mull.u r52.w, r48.w, c2.z
1400[46f000d4_201000c3] shr.b r53.x, r48.w, 16
1401[465000d2_00d200c3] mull.u r52.z, r48.w, r52.z
1402[465000d4_00d4100a] mull.u r53.x, c2.z, r53.x
1403[46d000d2_201000d2] shl.b r52.z, r52.z, 16
1404[46d000d4_201000d4] shl.b r53.x, r53.x, 16
1405[421000d2_00d300d2] add.u r52.z, r52.z, r52.w
1406[421000d4_00d200d4] add.u r53.x, r53.x, r52.z
1407[46d0002c_20020004] shl.b r11.x, r1.x, 2
1408[202cc02d_00000004] mov.u32u32 r11.y, c1.x
1409[202cc02e_00000005] mov.u32u32 r11.z, c1.y
1410[00000000_00000000] nop
1411[4218182c_002c00d4] (ss)(nop3) add.u r11.x, r53.x, r11.x
1412[00000200_00000000] (rpt2)nop
1413[c0d65b2c_01800028] stg.a.u32 g[r11.y+(r11.x<<2)], r5.x, 1
1414[07820000_00000000] prede
1415[00000600_00000000] (rpt6)nop
1416[438808f8_0000003d] (nop3) and.b p0.x, hr15.y, hr0.x
1417[00000200_00000000] (rpt2)nop
1418[06820000_00000000] predt
1419[46f000d5_2010100a] shr.b r53.y, c2.z, 16
1420[465000d6_100a00c3] mull.u r53.z, r48.w, c2.z
1421[46f000d7_201000c3] shr.b r53.w, r48.w, 16
1422[465000d5_00d500c3] mull.u r53.y, r48.w, r53.y
1423[465000d7_00d7100a] mull.u r53.w, c2.z, r53.w
1424[46d000d5_201000d5] shl.b r53.y, r53.y, 16
1425[46d000d7_201000d7] shl.b r53.w, r53.w, 16
1426[421000d5_00d600d5] add.u r53.y, r53.y, r53.z
1427[421000d7_00d500d7] add.u r53.w, r53.w, r53.y
1428[421000d7_200100d7] add.u r53.w, r53.w, 1
1429[46d0002f_20020004] shl.b r11.w, r1.x, 2
1430[202cc030_00000004] mov.u32u32 r12.x, c1.x
1431[202cc031_00000005] mov.u32u32 r12.y, c1.y
1432[00000000_00000000] nop
1433[4218182f_002f00d7] (ss)(nop3) add.u r11.w, r53.w, r11.w
1434[00000200_00000000] (rpt2)nop
1435[c0d6612f_01800020] stg.a.u32 g[r12.x+(r11.w<<2)], r4.x, 1
1436[07820000_00000000] prede
1437[00000600_00000000] (rpt6)nop
1438[438808f8_0001003d] (nop3) and.b p0.x, hr15.y, hr0.y
1439[00000200_00000000] (rpt2)nop
1440[06820000_00000000] predt
1441[46f000d8_2010100a] shr.b r54.x, c2.z, 16
1442[465000d9_100a00c3] mull.u r54.y, r48.w, c2.z
1443[46f000da_201000c3] shr.b r54.z, r48.w, 16
1444[465000d8_00d800c3] mull.u r54.x, r48.w, r54.x
1445[465000da_00da100a] mull.u r54.z, c2.z, r54.z
1446[46d000d8_201000d8] shl.b r54.x, r54.x, 16
1447[46d000da_201000da] shl.b r54.z, r54.z, 16
1448[421000d8_00d900d8] add.u r54.x, r54.x, r54.y
1449[421000da_00d800da] add.u r54.z, r54.z, r54.x
1450[421000da_200200da] add.u r54.z, r54.z, 2
1451[46d00032_20020004] shl.b r12.z, r1.x, 2
1452[202cc033_00000004] mov.u32u32 r12.w, c1.x
1453[202cc034_00000005] mov.u32u32 r13.x, c1.y
1454[00000000_00000000] nop
1455[42181832_003200da] (ss)(nop3) add.u r12.z, r54.z, r12.z
1456[00000200_00000000] (rpt2)nop
1457[c0d66732_01800018] stg.a.u32 g[r12.w+(r12.z<<2)], r3.x, 1
1458[07820000_00000000] prede
1459[00000600_00000000] (rpt6)nop
1460[438808f8_0002003d] (nop3) and.b p0.x, hr15.y, hr0.z
1461[00000200_00000000] (rpt2)nop
1462[06820000_00000000] predt
1463[46f000db_2010100a] shr.b r54.w, c2.z, 16
1464[465000dc_100a00c3] mull.u r55.x, r48.w, c2.z
1465[465000db_00db00c3] mull.u r54.w, r48.w, r54.w
1466[46d000db_201000db] shl.b r54.w, r54.w, 16
1467[46f000c3_201000c3] shr.b r48.w, r48.w, 16
1468[421000db_00dc00db] add.u r54.w, r54.w, r55.x
1469[465000c3_00c3100a] mull.u r48.w, c2.z, r48.w
1470[46d000c3_201000c3] shl.b r48.w, r48.w, 16
1471[421000c3_00db00c3] add.u r48.w, r48.w, r54.w
1472[421000c3_200300c3] add.u r48.w, r48.w, 3
1473[46d00035_20020004] shl.b r13.y, r1.x, 2
1474[202cc036_00000004] mov.u32u32 r13.z, c1.x
1475[202cc037_00000005] mov.u32u32 r13.w, c1.y
1476[00000000_00000000] nop
1477[42181835_003500c3] (ss)(nop3) add.u r13.y, r48.w, r13.y
1478[00000200_00000000] (rpt2)nop
1479[c0d66d35_01800010] stg.a.u32 g[r13.z+(r13.y<<2)], r2.x, 1
1480[07820000_00000000] prede
1481[00000600_00000000] (rpt6)nop
1482[438808f8_000c00cc] (nop3) and.b p0.x, hr51.x, hr3.x
1483[00000200_00000000] (rpt2)nop
1484[06820000_00000000] predt
1485[46f000dd_2010100a] shr.b r55.y, c2.z, 16
1486[465000de_100a00c4] mull.u r55.z, r49.x, c2.z
1487[46f000df_201000c4] shr.b r55.w, r49.x, 16
1488[465000dd_00dd00c4] mull.u r55.y, r49.x, r55.y
1489[465000df_00df100a] mull.u r55.w, c2.z, r55.w
1490[46d000dd_201000dd] shl.b r55.y, r55.y, 16
1491[46d000df_201000df] shl.b r55.w, r55.w, 16
1492[421000dd_00de00dd] add.u r55.y, r55.y, r55.z
1493[421000df_00dd00df] add.u r55.w, r55.w, r55.y
1494[46d00038_20020004] shl.b r14.x, r1.x, 2
1495[202cc039_00000004] mov.u32u32 r14.y, c1.x
1496[202cc03a_00000005] mov.u32u32 r14.z, c1.y
1497[00000000_00000000] nop
1498[42181838_003800df] (ss)(nop3) add.u r14.x, r55.w, r14.x
1499[00000200_00000000] (rpt2)nop
1500[c0d67338_01800026] stg.a.u32 g[r14.y+(r14.x<<2)], r4.w, 1
1501[07820000_00000000] prede
1502[00000600_00000000] (rpt6)nop
1503[438808f8_0000003e] (nop3) and.b p0.x, hr15.z, hr0.x
1504[00000200_00000000] (rpt2)nop
1505[06820000_00000000] predt
1506[46f000c0_2010100a] shr.b r48.x, c2.z, 16
1507[465000c1_100a00c4] mull.u r48.y, r49.x, c2.z
1508[46f000c2_201000c4] shr.b r48.z, r49.x, 16
1509[465000c0_00c000c4] mull.u r48.x, r49.x, r48.x
1510[465000c2_00c2100a] mull.u r48.z, c2.z, r48.z
1511[46d000c0_201000c0] shl.b r48.x, r48.x, 16
1512[46d000c2_201000c2] shl.b r48.z, r48.z, 16
1513[421000c0_00c100c0] add.u r48.x, r48.x, r48.y
1514[421000c2_00c000c2] add.u r48.z, r48.z, r48.x
1515[421000c2_200100c2] add.u r48.z, r48.z, 1
1516[46d0003b_20020004] shl.b r14.w, r1.x, 2
1517[202cc03c_00000004] mov.u32u32 r15.x, c1.x
1518[202cc03d_00000005] mov.u32u32 r15.y, c1.y
1519[00000000_00000000] nop
1520[4218183b_003b00c2] (ss)(nop3) add.u r14.w, r48.z, r14.w
1521[00000200_00000000] (rpt2)nop
1522[c0d6793b_0180001e] stg.a.u32 g[r15.x+(r14.w<<2)], r3.w, 1
1523[07820000_00000000] prede
1524[00000600_00000000] (rpt6)nop
1525[438808f8_0001003e] (nop3) and.b p0.x, hr15.z, hr0.y
1526[00000200_00000000] (rpt2)nop
1527[06820000_00000000] predt
1528[46f000c3_2010100a] shr.b r48.w, c2.z, 16
1529[465000c5_100a00c4] mull.u r49.y, r49.x, c2.z
1530[46f000c7_201000c4] shr.b r49.w, r49.x, 16
1531[465000c3_00c300c4] mull.u r48.w, r49.x, r48.w
1532[465000c7_00c7100a] mull.u r49.w, c2.z, r49.w
1533[46d000c3_201000c3] shl.b r48.w, r48.w, 16
1534[46d000c7_201000c7] shl.b r49.w, r49.w, 16
1535[421000c3_00c500c3] add.u r48.w, r48.w, r49.y
1536[421000c7_00c300c7] add.u r49.w, r49.w, r48.w
1537[421000c7_200200c7] add.u r49.w, r49.w, 2
1538[46d0003e_20020004] shl.b r15.z, r1.x, 2
1539[202cc03f_00000004] mov.u32u32 r15.w, c1.x
1540[202cc040_00000005] mov.u32u32 r16.x, c1.y
1541[00000000_00000000] nop
1542[4218183e_003e00c7] (ss)(nop3) add.u r15.z, r49.w, r15.z
1543[00000200_00000000] (rpt2)nop
1544[c0d67f3e_01800016] stg.a.u32 g[r15.w+(r15.z<<2)], r2.w, 1
1545[07820000_00000000] prede
1546[00000600_00000000] (rpt6)nop
1547[438808f9_000c00cc] (nop3) and.b p0.y, hr51.x, hr3.x
1548[00000200_00000000] (rpt2)nop
1549[00b0a020_00000012] brao !p0.y, !p0.z, #l1567
1550[46f000c8_2010100a] shr.b r50.x, c2.z, 16
1551[465000c9_100a00c4] mull.u r50.y, r49.x, c2.z
1552[465000c8_00c800c4] mull.u r50.x, r49.x, r50.x
1553[46d000c8_201000c8] shl.b r50.x, r50.x, 16
1554[46f000c4_201000c4] shr.b r49.x, r49.x, 16
1555[421000c8_00c900c8] add.u r50.x, r50.x, r50.y
1556[465000c4_00c4100a] mull.u r49.x, c2.z, r49.x
1557[46d000c4_201000c4] shl.b r49.x, r49.x, 16
1558[421000c4_00c800c4] add.u r49.x, r49.x, r50.x
1559[421000c4_200300c4] add.u r49.x, r49.x, 3
1560[46d00004_20020004] shl.b r1.x, r1.x, 2
1561[202cc041_00000004] mov.u32u32 r16.y, c1.x
1562[202cc042_00000005] mov.u32u32 r16.z, c1.y
1563[00000000_00000000] nop
1564[42181804_000400c4] (ss)(nop3) add.u r1.x, r49.x, r1.x
1565[00000200_00000000] (rpt2)nop
1566[c0d68304_0180000e] stg.a.u32 g[r16.y+(r1.x<<2)], r1.w, 1
1567[0b000000_00000000] l1567:
1567[0b000000_00000000] (jp)end
1568[00000000_00000000] nop
1569[00000000_00000000] nop
1570[00000000_00000000] nop
1571[00000000_00000000] nop
1572[00000000_00000000] nop
1573[00000000_00000000] nop
1574[00000000_00000000] nop
1575[00000000_00000000] nop
1576[00000000_00000000] nop
1577[00000000_00000000] nop
1578[00000000_00000000] nop
1579[00000000_00000000] nop
1580[00000000_00000000] nop
1581[00000000_00000000] nop
1582[00000000_00000000] nop
1583[00000000_00000000] nop
