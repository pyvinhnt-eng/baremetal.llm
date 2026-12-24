  0[03820000_00000006] shps #l6
  1[02820000_00000005] getone #l6
  2[46f000c3_20021007] shr.b r48.w, c1.w, 2
  3[00001000_00000000] (ss)nop
  4[c7060010_01800186] stc.u32 c[16], r48.w, 1
  5[14021000_00000000] (sy)(ss)shpe
  6[4ed000c0_200600c0] l6:
  6[4ed000c0_200600c0] (jp)shl.b r48.x, r48.x, 6
  7[20244003_00000006] mov.f32f32 r0.w, c1.z
  8[42181800_000000c0] (ss)(nop3) add.u r0.x, r48.x, r0.x
  9[46d80804_20020000] (nop3) shl.b r1.x, r0.x, 2
 10[429808f9_10080004] (nop3) cmps.u.lt p0.y, r1.x, c2.x
 11[00000200_00000000] (rpt2)nop
 12[00b00000_00000181] br !p0.y, #l397
 13[204cc0c4_00000000] mov.u32u32 r49.x, 0
 14[42100000_00001010] add.u r0.x, c4.x, r0.x
 15[204cc005_00000000] mov.u32u32 r1.y, 0
 16[204cc008_00000000] mov.u32u32 r2.x, 0
 17[204cc007_00000000] mov.u32u32 r1.w, 0
 18[204cc006_00000000] mov.u32u32 r1.z, 0
 19[429340ca_100600c4] l19:
 19[429340ca_100600c4] cmps.u.ge hr50.z, r49.x, c1.z
 20[42ad18f9_200000ca] (ss)(nop3) cmps.s.ne p0.y, hr50.z, h(0)
 21[00000200_00000000] (rpt2)nop
 22[00a00000_00000157] br p0.y, #l365
 23[46f000c6_201000c4] shr.b r49.z, r49.x, 16
 24[465000c7_204900c4] mull.u r49.w, r49.x, 73
 25[465000c6_00c62049] mull.u r49.z, 73, r49.z
 26[46d000c6_201000c6] shl.b r49.z, r49.z, 16
 27[421000c6_00c700c6] add.u r49.z, r49.z, r49.w
 28[421000c8_200100c6] add.u r50.x, r49.z, 1
 29[202cc00a_00000002] mov.u32u32 r2.z, c0.z
 30[202cc00b_00000003] mov.u32u32 r2.w, c0.w
 31[46500009_10060000] mull.u r2.y, r0.x, c1.z
 32[202cc00c_00000000] mov.u32u32 r3.x, c0.x
 33[61818009_00090000] madsh.m16 r2.y, r0.x, r0.w, r2.y
 34[202cc00d_00000001] mov.u32u32 r3.y, c0.y
 35[4210100f_204100c6] (ss)add.u r3.w, r49.z, 65
 36[42100010_204500c6] add.u r4.x, r49.z, 69
 37[61800009_00091006] madsh.m16 r2.y, c1.z, r0.x, r2.y
 38[200cc011_000000c6] mov.u32u32 r4.y, r49.z
 39[204cc01f_00000000] mov.u32u32 r7.w, 0
 40[204cc022_00000000] mov.u32u32 r8.z, 0
 41[42100009_00c40009] add.u r2.y, r2.y, r49.x
 42[c0060012_04c2801f] ldg.a.u32 r4.z, g[r2.z+(r3.w<<2)], 4
 43[204cc021_00000000] mov.u32u32 r8.y, 0
 44[c0060016_04c28021] ldg.a.u32 r5.z, g[r2.z+(r4.x<<2)], 4
 45[204cc020_00000000] mov.u32u32 r8.x, 0
 46[00000000_00000000] nop
 47[46d0000e_20020009] shl.b r3.z, r2.y, 2
 48[c006001a_01c28023] ldg.a.u32 r6.z, g[r2.z+(r4.y<<2)], 1
 49[00000100_00000000] (rpt1)nop
 50[c006001b_04c32013] ldg.a.u32 r6.w, g[r3.x+(r2.y<<4)], 4
 51[300cc0c9_00000012] (sy)mov.u32u32 r50.y, r4.z
 52[200cc0ca_00000013] mov.u32u32 r50.z, r4.w
 53[200cc0cb_00000014] mov.u32u32 r50.w, r5.x
 54[200cc0cc_00000015] mov.u32u32 r51.x, r5.y
 55[200cc0cd_00000016] mov.u32u32 r51.y, r5.z
 56[200cc0ce_00000017] mov.u32u32 r51.z, r5.w
 57[200cc0cf_00000018] mov.u32u32 r51.w, r6.x
 58[200cc0d0_00000019] mov.u32u32 r52.x, r6.y
 59[46d010d1_201000c9] (ss)shl.b r52.y, r50.y, 16
 60[471000d5_201000c9] ashr.b r53.y, r50.y, 16
 61[46d000d2_201000ca] shl.b r52.z, r50.z, 16
 62[471000d6_201000ca] ashr.b r53.z, r50.z, 16
 63[46d000d3_201000cb] shl.b r52.w, r50.w, 16
 64[471000d7_201000cb] ashr.b r53.w, r50.w, 16
 65[46d000d4_201000cc] shl.b r53.x, r51.x, 16
 66[471000d8_201000cc] ashr.b r54.x, r51.x, 16
 67[46d00bc0_201000cd] (rpt3)shl.b r48.x, (r)r51.y, 16
 68[471000d9_201000d1] ashr.b r54.y, r52.y, 16
 69[471000c9_201000cd] ashr.b r50.y, r51.y, 16
 70[471000da_201000d2] ashr.b r54.z, r52.z, 16
 71[471000ca_201000ce] ashr.b r50.z, r51.z, 16
 72[471000db_201000d3] ashr.b r54.w, r52.w, 16
 73[471000cb_201000cf] ashr.b r50.w, r51.w, 16
 74[471000dc_201000d4] ashr.b r55.x, r53.x, 16
 75[471000cc_201000d0] ashr.b r51.x, r52.x, 16
 76[421000d9_00d500d9] add.u r54.y, r54.y, r53.y
 77[47100bd1_201000c0] (rpt3)ashr.b r52.y, (r)r48.x, 16
 78[421000d9_00da00d9] add.u r54.y, r54.y, r54.z
 79[204cc0d5_00000000] mov.u32u32 r53.y, 0
 80[421000d9_00d600d9] add.u r54.y, r54.y, r53.z
 81[421000d9_00db00d9] add.u r54.y, r54.y, r54.w
 82[421000d9_00d700d9] add.u r54.y, r54.y, r53.w
 83[421000d9_00dc00d9] add.u r54.y, r54.y, r55.x
 84[421000d9_00d800d9] add.u r54.y, r54.y, r54.x
 85[421000d9_00d100d9] add.u r54.y, r54.y, r52.y
 86[421000d9_00c900d9] add.u r54.y, r54.y, r50.y
 87[421000d9_00d200d9] add.u r54.y, r54.y, r52.z
 88[421000d9_00ca00d9] add.u r54.y, r54.y, r50.z
 89[421000d9_00d300d9] add.u r54.y, r54.y, r52.w
 90[421000d9_00cb00d9] add.u r54.y, r54.y, r50.w
 91[421000d9_00d400d9] add.u r54.y, r54.y, r53.x
 92[421000d9_00cc00d9] add.u r54.y, r54.y, r51.x
 93[46d000d6_200400d5] l93:
 93[46d000d6_200400d5] shl.b r53.z, r53.y, 4
 94[421000d7_00d600c8] add.u r53.w, r50.x, r53.z
 95[421000da_200400d6] add.u r54.z, r53.z, 4
 96[421000dd_00da00c8] add.u r55.y, r50.x, r54.z
 97[421000db_200800d6] add.u r54.w, r53.z, 8
 98[421000de_00db00c8] add.u r55.z, r50.x, r54.w
 99[421000dc_200c00d6] add.u r55.x, r53.z, 12
100[421000df_00dc00c8] add.u r55.w, r50.x, r55.x
101[202cc023_00000002] mov.u32u32 r8.w, c0.z
102[202cc024_00000003] mov.u32u32 r9.x, c0.w
103[204cc028_00000000] mov.u32u32 r10.x, 0
104[204cc02e_00000000] mov.u32u32 r11.z, 0
105[204cc034_00000000] mov.u32u32 r13.x, 0
106[204cc03d_00000000] mov.u32u32 r15.y, 0
107[200cd039_000000d7] (ss)mov.u32u32 r14.y, r53.w
108[200cc03a_000000dd] mov.u32u32 r14.z, r55.y
109[42100026_00d5000e] add.u r9.z, r3.z, r53.y
110[421000d5_200100d5] add.u r53.y, r53.y, 1
111[204cc025_03030303] mov.u32u32 r9.y, 0x3030303
112[200cc03b_000000de] mov.u32u32 r14.w, r55.z
113[200cc046_000000df] mov.u32u32 r17.z, r55.w
114[46d00027_20020026] shl.b r9.w, r9.z, 2
115[c0060042_04c8c073] ldg.a.u32 r16.z, g[r8.w+(r14.y<<2)], 4
116[00000000_00000000] nop
117[c0060016_04c8c075] ldg.a.u32 r5.z, g[r8.w+(r14.z<<2)], 4
118[429318f9_200400d5] (ss)(nop1) cmps.u.ge p0.y, r53.y, 4
119[4210002d_20010027] add.u r11.y, r9.w, 1
120[42100033_20020027] add.u r12.w, r9.w, 2
121[4210003c_20030027] add.u r15.x, r9.w, 3
122[a0003f29_0000004f] isam.1d (u32)(xyzw)r10.y, r9.w, s#0, t#0
123[00000300_00000000] (rpt3)nop
124[a0003f2f_0000005b] isam.1d (u32)(xyzw)r11.w, r11.y, s#0, t#0
125[00000000_00000000] nop
126[a0003f35_00000067] isam.1d (u32)(xyzw)r13.y, r12.w, s#0, t#0
127[00000000_00000000] nop
128[a0003f3e_00000079] isam.1d (u32)(xyzw)r15.z, r15.x, s#0, t#0
129[53900047_10200029] (sy)and.b r17.w, r10.y, c8.x
130[200cc002_00000043] mov.u32u32 r0.z, r16.w
131[6414844b_00253002] shrm r18.w, 2, r10.y, r9.y
132[4390004d_1020002f] and.b r19.y, r11.w, c8.x
133[66a38022_00226042] dp2acc.mixed.low r8.z, r16.z, r17.w, r8.z
134[64178451_00253002] shrm r20.y, 2, r11.w, r9.y
135[43900009_10200035] and.b r2.y, r13.y, c8.x
136[66a68021_00216042] dp2acc.mixed.low r8.y, r16.z, r19.y, r8.y
137[66a38047_40226042] dp2acc.mixed.high r17.w, r16.z, r17.w, r8.z
138[43900010_1020003e] and.b r4.x, r15.z, c8.x
139[66848020_00206042] dp2acc.mixed.low r8.x, r16.z, r2.y, r8.x
140[66a6804d_40216042] dp2acc.mixed.high r19.y, r16.z, r19.y, r8.y
141[66a58047_00476002] dp2acc.mixed.low r17.w, r0.z, r18.w, r17.w
142[200cc002_00000043] mov.u32u32 r0.z, r16.w
143[6688001f_001f6042] dp2acc.mixed.low r7.w, r16.z, r4.x, r7.w
144[641a840d_00253002] shrm r3.y, 2, r13.y, r9.y
145[641f0414_00253002] shrm r5.x, 2, r15.z, r9.y
146[66a5804b_40476002] dp2acc.mixed.high r18.w, r0.z, r18.w, r17.w
147[200cc002_00000043] mov.u32u32 r0.z, r16.w
148[66848009_40206042] dp2acc.mixed.high r2.y, r16.z, r2.y, r8.x
149[66880042_401f6042] dp2acc.mixed.high r16.z, r16.z, r4.x, r7.w
150[6414844c_00253004] shrm r19.x, 4, r10.y, r9.y
151[66a8804d_004d6002] dp2acc.mixed.low r19.y, r0.z, r20.y, r19.y
152[200cc002_00000043] mov.u32u32 r0.z, r16.w
153[668a0042_00426043] dp2acc.mixed.low r16.z, r16.w, r5.x, r16.z
154[64178452_00253004] shrm r20.z, 4, r11.w, r9.y
155[641a840f_00253004] shrm r3.w, 4, r13.y, r9.y
156[66a88051_404d6002] dp2acc.mixed.high r20.y, r0.z, r20.y, r19.y
157[200cc002_00000043] mov.u32u32 r0.z, r16.w
158[641f0415_00253004] shrm r5.y, 4, r15.z, r9.y
159[66a6004b_004b6044] dp2acc.mixed.low r18.w, r17.x, r19.x, r18.w
160[66a90051_00516044] dp2acc.mixed.low r20.y, r17.x, r20.z, r20.y
161[66868009_00096002] dp2acc.mixed.low r2.y, r0.z, r3.y, r2.y
162[200cc002_00000043] mov.u32u32 r0.z, r16.w
163[668a0043_40426043] dp2acc.mixed.high r16.w, r16.w, r5.x, r16.z
164[64148429_00253006] shrm r10.y, 6, r10.y, r9.y
165[6417842f_00253006] shrm r11.w, 6, r11.w, r9.y
166[6686800d_40096002] dp2acc.mixed.high r3.y, r0.z, r3.y, r2.y
167[668a8043_00436044] dp2acc.mixed.low r16.w, r17.x, r5.y, r16.w
168[641a8435_00253006] shrm r13.y, 6, r13.y, r9.y
169[641f043e_00253006] shrm r15.z, 6, r15.z, r9.y
170[6687800d_000d6044] dp2acc.mixed.low r3.y, r17.x, r3.w, r3.y
171[66a6004c_404b6044] dp2acc.mixed.high r19.x, r17.x, r19.x, r18.w
172[66a90052_40516044] dp2acc.mixed.high r20.z, r17.x, r20.z, r20.y
173[200cc002_00000045] mov.u32u32 r0.z, r17.y
174[6687800f_400d6044] dp2acc.mixed.high r3.w, r17.x, r3.w, r3.y
175[668a8044_40436044] dp2acc.mixed.high r17.x, r17.x, r5.y, r16.w
176[6694804c_004c6045] dp2acc.mixed.low r19.x, r17.y, r10.y, r19.x
177[66978052_00526045] dp2acc.mixed.low r20.z, r17.y, r11.w, r20.z
178[669a800f_000f6002] dp2acc.mixed.low r3.w, r0.z, r13.y, r3.w
179[669f0044_00446045] dp2acc.mixed.low r17.x, r17.y, r15.z, r17.x
180[200cc002_00000045] mov.u32u32 r0.z, r17.y
181[43900048_1020002a] and.b r18.x, r10.z, c8.x
182[4390004e_10200030] and.b r19.z, r12.x, c8.x
183[4390000a_10200036] and.b r2.z, r13.z, c8.x
184[43900011_1020003f] and.b r4.y, r15.w, c8.x
185[66948029_404c6045] dp2acc.mixed.high r10.y, r17.y, r10.y, r19.x
186[6697802f_40526045] dp2acc.mixed.high r11.w, r17.y, r11.w, r20.z
187[669a8035_400f6002] dp2acc.mixed.high r13.y, r0.z, r13.y, r3.w
188[669f0045_40446045] dp2acc.mixed.high r17.y, r17.y, r15.z, r17.x
189[66a40029_00296016] dp2acc.mixed.low r10.y, r5.z, r18.x, r10.y
190[66a7002f_002f6016] dp2acc.mixed.low r11.w, r5.z, r19.z, r11.w
191[66850035_00356016] dp2acc.mixed.low r13.y, r5.z, r2.z, r13.y
192[66888045_00456016] dp2acc.mixed.low r17.y, r5.z, r4.y, r17.y
193[641b0426_00253002] shrm r9.z, 2, r13.z, r9.y
194[641f8428_00253002] shrm r10.x, 2, r15.w, r9.y
195[64180421_00253002] shrm r8.y, 2, r12.x, r9.y
196[6415041f_00253002] shrm r7.w, 2, r10.z, r9.y
197[66a40048_40296016] dp2acc.mixed.high r18.x, r5.z, r18.x, r10.y
198[66a7004e_402f6016] dp2acc.mixed.high r19.z, r5.z, r19.z, r11.w
199[6685000a_40356016] dp2acc.mixed.high r2.z, r5.z, r2.z, r13.y
200[66888016_40456016] dp2acc.mixed.high r5.z, r5.z, r4.y, r17.y
201[668f8048_00486017] dp2acc.mixed.low r18.x, r5.w, r7.w, r18.x
202[6690804e_004e6017] dp2acc.mixed.low r19.z, r5.w, r8.y, r19.z
203[6693000a_000a6017] dp2acc.mixed.low r2.z, r5.w, r9.z, r2.z
204[66940016_00166017] dp2acc.mixed.low r5.z, r5.w, r10.x, r5.z
205[641b0427_00253004] shrm r9.w, 4, r13.z, r9.y
206[641f842d_00253004] shrm r11.y, 4, r15.w, r9.y
207[64180422_00253004] shrm r8.z, 4, r12.x, r9.y
208[64150420_00253004] shrm r8.x, 4, r10.z, r9.y
209[668f801f_40486017] dp2acc.mixed.high r7.w, r5.w, r7.w, r18.x
210[66908021_404e6017] dp2acc.mixed.high r8.y, r5.w, r8.y, r19.z
211[66930026_400a6017] dp2acc.mixed.high r9.z, r5.w, r9.z, r2.z
212[66940017_40166017] dp2acc.mixed.high r5.w, r5.w, r10.x, r5.z
213[6690001f_001f6018] dp2acc.mixed.low r7.w, r6.x, r8.x, r7.w
214[66910021_00216018] dp2acc.mixed.low r8.y, r6.x, r8.z, r8.y
215[66938026_00266018] dp2acc.mixed.low r9.z, r6.x, r9.w, r9.z
216[66968017_00176018] dp2acc.mixed.low r5.w, r6.x, r11.y, r5.w
217[66900020_401f6018] dp2acc.mixed.high r8.x, r6.x, r8.x, r7.w
218[66910022_40216018] dp2acc.mixed.high r8.z, r6.x, r8.z, r8.y
219[66938027_40266018] dp2acc.mixed.high r9.w, r6.x, r9.w, r9.z
220[66968018_40176018] dp2acc.mixed.high r6.x, r6.x, r11.y, r5.w
221[c0060014_04c8c077] ldg.a.u32 r5.x, g[r8.w+(r14.w<<2)], 4
222[64180430_00253006] shrm r12.x, 6, r12.x, r9.y
223[6415042a_00253006] shrm r10.z, 6, r10.z, r9.y
224[43900049_1020002b] and.b r18.y, r10.w, c8.x
225[641b0436_00253006] shrm r13.z, 6, r13.z, r9.y
226[66980022_00226019] dp2acc.mixed.low r8.z, r6.y, r12.x, r8.z
227[66950020_00206019] dp2acc.mixed.low r8.x, r6.y, r10.z, r8.x
228[641f843f_00253006] shrm r15.w, 6, r15.w, r9.y
229[669b0027_00276019] dp2acc.mixed.low r9.w, r6.y, r13.z, r9.w
230[66980030_40226019] dp2acc.mixed.high r12.x, r6.y, r12.x, r8.z
231[6695002a_40206019] dp2acc.mixed.high r10.z, r6.y, r10.z, r8.x
232[c006001f_04c8c08d] ldg.a.u32 r7.w, g[r8.w+(r17.z<<2)], 4
233[669f8018_00186019] dp2acc.mixed.low r6.x, r6.y, r15.w, r6.x
234[4390004f_10200031] and.b r19.w, r12.y, c8.x
235[6415842e_00253002] shrm r11.z, 2, r10.w, r9.y
236[4390000b_10200037] and.b r2.w, r13.w, c8.x
237[43900012_10200040] and.b r4.z, r16.x, c8.x
238[669b0036_40276019] dp2acc.mixed.high r13.z, r6.y, r13.z, r9.w
239[669f8019_40186019] dp2acc.mixed.high r6.y, r6.y, r15.w, r6.x
240[641b843a_00253002] shrm r14.z, 2, r13.w, r9.y
241[64158433_00253004] shrm r12.w, 4, r10.w, r9.y
242[64188434_00253002] shrm r13.x, 2, r12.y, r9.y
243[6420043d_00253002] shrm r15.y, 2, r16.x, r9.y
244[64188439_00253004] shrm r14.y, 4, r12.y, r9.y
245[641b843c_00253004] shrm r15.x, 4, r13.w, r9.y
246[6420043e_00253004] shrm r15.z, 4, r16.x, r9.y
247[6415842b_00253006] shrm r10.w, 6, r10.w, r9.y
248[4390004a_1020002c] and.b r18.z, r11.x, c8.x
249[64188431_00253006] shrm r12.y, 6, r12.y, r9.y
250[641b8437_00253006] shrm r13.w, 6, r13.w, r9.y
251[64200440_00253006] shrm r16.x, 6, r16.x, r9.y
252[43900050_10200032] and.b r20.x, r12.z, c8.x
253[4390000c_10200038] and.b r3.x, r14.x, c8.x
254[43900013_10200041] and.b r4.w, r16.y, c8.x
255[64160442_00253002] shrm r16.z, 2, r11.x, r9.y
256[6420844d_00253002] shrm r19.y, 2, r16.y, r9.y
257[641c044b_00253002] shrm r18.w, 2, r14.x, r9.y
258[64190444_00253002] shrm r17.x, 2, r12.z, r9.y
259[64190447_00253004] shrm r17.w, 4, r12.z, r9.y
260[64208451_00253004] shrm r20.y, 4, r16.y, r9.y
261[64160443_00253004] shrm r16.w, 4, r11.x, r9.y
262[641c044c_00253004] shrm r19.x, 4, r14.x, r9.y
263[64190432_00253006] shrm r12.z, 6, r12.z, r9.y
264[64208441_00253006] shrm r16.y, 6, r16.y, r9.y
265[6416042c_00253006] shrm r11.x, 6, r11.x, r9.y
266[641c0438_00253006] shrm r14.x, 6, r14.x, r9.y
267[76a4802a_002a6014] (sy)dp2acc.mixed.low r10.z, r5.x, r18.y, r10.z
268[66a78030_00306014] dp2acc.mixed.low r12.x, r5.x, r19.w, r12.x
269[66858036_00366014] dp2acc.mixed.low r13.z, r5.x, r2.w, r13.z
270[66890019_00196014] dp2acc.mixed.low r6.y, r5.x, r4.z, r6.y
271[66a48049_402a6014] dp2acc.mixed.high r18.y, r5.x, r18.y, r10.z
272[66a7804f_40306014] dp2acc.mixed.high r19.w, r5.x, r19.w, r12.x
273[6685800b_40366014] dp2acc.mixed.high r2.w, r5.x, r2.w, r13.z
274[66890014_40196014] dp2acc.mixed.high r5.x, r5.x, r4.z, r6.y
275[66970049_00496015] dp2acc.mixed.low r18.y, r5.y, r11.z, r18.y
276[669a004f_004f6015] dp2acc.mixed.low r19.w, r5.y, r13.x, r19.w
277[669d000b_000b6015] dp2acc.mixed.low r2.w, r5.y, r14.z, r2.w
278[669e8014_00146015] dp2acc.mixed.low r5.x, r5.y, r15.y, r5.x
279[6697002e_40496015] dp2acc.mixed.high r11.z, r5.y, r11.z, r18.y
280[200cc001_00000016] mov.u32u32 r0.y, r5.z
281[200cc002_00000017] mov.u32u32 r0.z, r5.w
282[669a0034_404f6015] dp2acc.mixed.high r13.x, r5.y, r13.x, r19.w
283[6699802e_002e6016] dp2acc.mixed.low r11.z, r5.z, r12.w, r11.z
284[669d003a_400b6015] dp2acc.mixed.high r14.z, r5.y, r14.z, r2.w
285[669e8015_40146015] dp2acc.mixed.high r5.y, r5.y, r15.y, r5.x
286[669c8034_00346016] dp2acc.mixed.low r13.x, r5.z, r14.y, r13.x
287[66998033_402e6016] dp2acc.mixed.high r12.w, r5.z, r12.w, r11.z
288[669e003a_003a6001] dp2acc.mixed.low r14.z, r0.y, r15.x, r14.z
289[669f0015_00156016] dp2acc.mixed.low r5.y, r5.z, r15.z, r5.y
290[200cc001_00000016] mov.u32u32 r0.y, r5.z
291[66958033_00336002] dp2acc.mixed.low r12.w, r0.z, r10.w, r12.w
292[200cc002_00000017] mov.u32u32 r0.z, r5.w
293[669c8039_40346016] dp2acc.mixed.high r14.y, r5.z, r14.y, r13.x
294[669e003c_403a6001] dp2acc.mixed.high r15.x, r0.y, r15.x, r14.z
295[669f0016_40156016] dp2acc.mixed.high r5.z, r5.z, r15.z, r5.y
296[6695802b_40336002] dp2acc.mixed.high r10.w, r0.z, r10.w, r12.w
297[200cc002_00000017] mov.u32u32 r0.z, r5.w
298[669b803c_003c6017] dp2acc.mixed.low r15.x, r5.w, r13.w, r15.x
299[66a00016_00166017] dp2acc.mixed.low r5.z, r5.w, r16.x, r5.z
300[66a5002b_002b601f] dp2acc.mixed.low r10.w, r7.w, r18.z, r10.w
301[66988039_00396002] dp2acc.mixed.low r14.y, r0.z, r12.y, r14.y
302[200cc002_00000017] mov.u32u32 r0.z, r5.w
303[200cc001_00000020] mov.u32u32 r0.y, r8.x
304[669b8037_403c6017] dp2acc.mixed.high r13.w, r5.w, r13.w, r15.x
305[66a5004a_402b601f] dp2acc.mixed.high r18.z, r7.w, r18.z, r10.w
306[66988031_40396002] dp2acc.mixed.high r12.y, r0.z, r12.y, r14.y
307[66a00017_40166017] dp2acc.mixed.high r5.w, r5.w, r16.x, r5.z
308[200cc002_0000001f] mov.u32u32 r0.z, r7.w
309[66860037_0037601f] dp2acc.mixed.low r13.w, r7.w, r3.x, r13.w
310[66a1004a_004a6001] dp2acc.mixed.low r18.z, r0.y, r16.z, r18.z
311[66a80031_0031601f] dp2acc.mixed.low r12.y, r7.w, r20.x, r12.y
312[66898017_00176002] dp2acc.mixed.low r5.w, r0.z, r4.w, r5.w
313[200cc001_00000020] mov.u32u32 r0.y, r8.x
314[200cc002_0000001f] mov.u32u32 r0.z, r7.w
315[6686000c_4037601f] dp2acc.mixed.high r3.x, r7.w, r3.x, r13.w
316[66a80050_4031601f] dp2acc.mixed.high r20.x, r7.w, r20.x, r12.y
317[66a10042_404a6001] dp2acc.mixed.high r16.z, r0.y, r16.z, r18.z
318[6689801f_40176002] dp2acc.mixed.high r7.w, r0.z, r4.w, r5.w
319[200cc001_00000020] mov.u32u32 r0.y, r8.x
320[66a5800c_000c6020] dp2acc.mixed.low r3.x, r8.x, r18.w, r3.x
321[66a18042_00426021] dp2acc.mixed.low r16.z, r8.y, r16.w, r16.z
322[66a6801f_001f6020] dp2acc.mixed.low r7.w, r8.x, r19.y, r7.w
323[66a20050_00506001] dp2acc.mixed.low r20.x, r0.y, r17.x, r20.x
324[200cc001_00000020] mov.u32u32 r0.y, r8.x
325[66a5804b_400c6020] dp2acc.mixed.high r18.w, r8.x, r18.w, r3.x
326[66a68020_401f6020] dp2acc.mixed.high r8.x, r8.x, r19.y, r7.w
327[66a18043_40426021] dp2acc.mixed.high r16.w, r8.y, r16.w, r16.z
328[66a20044_40506001] dp2acc.mixed.high r17.x, r0.y, r17.x, r20.x
329[66a6004b_004b6021] dp2acc.mixed.low r18.w, r8.y, r19.x, r18.w
330[66a88020_00206021] dp2acc.mixed.low r8.x, r8.y, r20.y, r8.x
331[200cc001_00000022] mov.u32u32 r0.y, r8.z
332[66a38044_00446021] dp2acc.mixed.low r17.x, r8.y, r17.w, r17.x
333[66a6004c_404b6021] dp2acc.mixed.high r19.x, r8.y, r19.x, r18.w
334[66960843_00436022] (nop1) dp2acc.mixed.low r16.w, r8.z, r11.x, r16.w
335[66a38047_40446021] dp2acc.mixed.high r17.w, r8.y, r17.w, r17.x
336[66a88021_40206021] dp2acc.mixed.high r8.y, r8.y, r20.y, r8.x
337[669c004c_004c6001] dp2acc.mixed.low r19.x, r0.y, r14.x, r19.x
338[200cc001_00000022] mov.u32u32 r0.y, r8.z
339[66990047_00476022] dp2acc.mixed.low r17.w, r8.z, r12.z, r17.w
340[66a08021_00216022] dp2acc.mixed.low r8.y, r8.z, r16.y, r8.y
341[6696002c_40436022] dp2acc.mixed.high r11.x, r8.z, r11.x, r16.w
342[669c0020_404c6001] dp2acc.mixed.high r8.x, r0.y, r14.x, r19.x
343[66990032_40476022] dp2acc.mixed.high r12.z, r8.z, r12.z, r17.w
344[66a0801f_40216022] dp2acc.mixed.high r7.w, r8.z, r16.y, r8.y
345[00a00000_00000005] br p0.y, #l350
346[200cc022_0000002c] mov.u32u32 r8.z, r11.x
347[00000000_00000000] nop
348[200cc021_00000032] mov.u32u32 r8.y, r12.z
349[01000000_ffffff00] jump #l93
350[421000c4_200100c4] l350:
350[421000c4_200100c4] add.u r49.x, r49.x, 1
351[4250002c_00d9002c] sub.u r11.x, r11.x, r54.y
352[42500020_00d90020] sub.u r8.x, r8.x, r54.y
353[42500032_00d90032] sub.u r12.z, r12.z, r54.y
354[4250001f_00d9001f] sub.u r7.w, r7.w, r54.y
355[40700b1b_001a001b] (rpt3)mul.f r6.w, (r)r6.w, r6.z
356[2014402c_0000002c] cov.s32f32 r11.x, r11.x
357[20144020_00000020] cov.s32f32 r8.x, r8.x
358[20144032_00000032] cov.s32f32 r12.z, r12.z
359[2014401f_0000001f] cov.s32f32 r7.w, r7.w
360[638d8008_0008002c] mad.f32 r2.x, r11.x, r6.w, r2.x
361[638e8006_00060020] mad.f32 r1.z, r8.x, r7.y, r1.z
362[638e0007_00070032] mad.f32 r1.w, r12.z, r7.x, r1.w
363[638f0005_0005001f] mad.f32 r1.y, r7.w, r7.z, r1.y
364[01000000_fffffea7] jump #l19
365[202cc023_00000004] l365:
365[202cc023_00000004] mov.u32u32 r8.w, c1.x
366[202cc024_00000005] mov.u32u32 r9.x, c1.y
367[42100025_20010004] add.u r9.y, r1.x, 1
368[42100026_20020004] add.u r9.z, r1.x, 2
369[42100804_20030004] (nop1) add.u r1.x, r1.x, 3
370[429008f8_10080025] (nop1) cmps.u.lt p0.x, r9.y, c2.x
371[c0d64700_01802010] stg.a.u32 g[r8.w+(r0.x<<4)], r2.x, 1
372[00000400_00000000] (rpt4)nop
373[06820000_00000000] predt
374[202cc027_00000004] mov.u32u32 r9.w, c1.x
375[202cc028_00000005] mov.u32u32 r10.x, c1.y
376[00000500_00000000] (rpt5)nop
377[c0d64f00_0180220e] stg.a.u32 g[r9.w+(((r0.x<<2)+1)<<2)], r1.w, 1
378[07820000_00000000] prede
379[00000600_00000000] (rpt6)nop
380[429808f8_10080026] (nop3) cmps.u.lt p0.x, r9.z, c2.x
381[00000200_00000000] (rpt2)nop
382[06820000_00000000] predt
383[202cc029_00000004] mov.u32u32 r10.y, c1.x
384[202cc02a_00000005] mov.u32u32 r10.z, c1.y
385[00000500_00000000] (rpt5)nop
386[c0d65300_0180240c] stg.a.u32 g[r10.y+(((r0.x<<2)+2)<<2)], r1.z, 1
387[07820000_00000000] prede
388[00000600_00000000] (rpt6)nop
389[429808f8_10080004] (nop3) cmps.u.lt p0.x, r1.x, c2.x
390[00000200_00000000] (rpt2)nop
391[06820000_00000000] predt
392[202cc02b_00000004] mov.u32u32 r10.w, c1.x
393[202cc02c_00000005] mov.u32u32 r11.x, c1.y
394[00000500_00000000] (rpt5)nop
395[c0d65700_0180260a] stg.a.u32 g[r10.w+(((r0.x<<2)+3)<<2)], r1.y, 1
396[07820000_00000000] prede
397[08000600_00000000] l397:
397[08000600_00000000] (jp)(rpt6)nop
398[03000000_00000000] end
399[00000000_00000000] nop
400[00000000_00000000] nop
401[00000000_00000000] nop
402[00000000_00000000] nop
403[00000000_00000000] nop
404[00000000_00000000] nop
405[00000000_00000000] nop
406[00000000_00000000] nop
407[00000000_00000000] nop
408[00000000_00000000] nop
409[00000000_00000000] nop
410[00000000_00000000] nop
411[00000000_00000000] nop
412[00000000_00000000] nop
413[00000000_00000000] nop
414[00000000_00000000] nop
415[00000000_00000000] nop
