  0[03820000_00000008] shps #l8
  1[02820000_00000007] getone #l8
  2[421000c3_27ff100b] add.u r48.w, c2.w, -1
  3[46f000c4_20021009] shr.b r49.x, c2.y, 2
  4[00001000_00000000] (ss)nop
  5[c7060010_01800186] stc.u32 c[16], r48.w, 1
  6[c7060011_01800188] stc.u32 c[17], r49.x, 1
  7[14021000_00000000] (sy)(ss)shpe
  8[4ed000c0_200600c0] l8:
  8[4ed000c0_200600c0] (jp)shl.b r48.x, r48.x, 6
  9[46d000c1_200100c1] shl.b r48.y, r48.y, 1
 10[429340ca_100b00c1] cmps.u.ge hr50.z, r48.y, c2.w
 11[20244003_00000008] mov.f32f32 r0.w, c2.x
 12[204cc004_00000000] mov.u32u32 r1.x, 0
 13[42101000_000000c0] (ss)add.u r0.x, r48.x, r0.x
 14[42ad00fa_200000ca] (nop2) cmps.s.ne p0.z, hr50.z, h(0)
 15[46d80805_20020000] (nop3) shl.b r1.y, r0.x, 2
 16[429b08f9_100a0005] (nop3) cmps.u.ge p0.y, r1.y, c2.z
 17[00000200_00000000] (rpt2)nop
 18[00c04020_00000792] brao p0.z, p0.y, #l1956
 19[421000c6_200100c1] add.u r49.z, r48.y, 1
 20[204cc0c8_00000000] mov.u32u32 r50.x, 0
 21[42d000c7_101000c6] min.u r49.w, r49.z, c4.x
 22[42100000_00001011] add.u r0.x, c4.y, r0.x
 23[204cc006_00000000] mov.u32u32 r1.z, 0
 24[204cc00d_00000000] mov.u32u32 r3.y, 0
 25[204cc00c_00000000] mov.u32u32 r3.x, 0
 26[204cc00b_00000000] mov.u32u32 r2.w, 0
 27[204cc00a_00000000] mov.u32u32 r2.z, 0
 28[204cc009_00000000] mov.u32u32 r2.y, 0
 29[204cc008_00000000] mov.u32u32 r2.x, 0
 30[204cc007_00000000] mov.u32u32 r1.w, 0
 31[429340d2_100800c8] l31:
 31[429340d2_100800c8] cmps.u.ge hr52.z, r50.x, c2.x
 32[42ad18f9_200000d2] (ss)(nop3) cmps.s.ne p0.y, hr52.z, h(0)
 33[00000200_00000000] (rpt2)nop
 34[00a00000_000006d0] br p0.y, #l1778
 35[46f000ca_20101008] shr.b r50.z, c2.x, 16
 36[465000cb_100800c1] mull.u r50.w, r48.y, c2.x
 37[46f000cc_201000c1] shr.b r51.x, r48.y, 16
 38[465000ca_00ca00c1] mull.u r50.z, r48.y, r50.z
 39[465000cc_00cc1008] mull.u r51.x, c2.x, r51.x
 40[46d000ca_201000ca] shl.b r50.z, r50.z, 16
 41[46d000cc_201000cc] shl.b r51.x, r51.x, 16
 42[421000ca_00cb00ca] add.u r50.z, r50.z, r50.w
 43[421000cc_00ca00cc] add.u r51.x, r51.x, r50.z
 44[421000cc_00c800cc] add.u r51.x, r51.x, r50.x
 45[46f000cd_201000cc] shr.b r51.y, r51.x, 16
 46[465000cd_00cd2049] mull.u r51.y, 73, r51.y
 47[465000cc_204900cc] mull.u r51.x, r51.x, 73
 48[46d000cd_201000cd] shl.b r51.y, r51.y, 16
 49[421000cd_00cc00cd] add.u r51.y, r51.y, r51.x
 50[46f000ce_20101008] shr.b r51.z, c2.x, 16
 51[465000cf_100800c7] mull.u r51.w, r49.w, c2.x
 52[46f000d0_201000c7] shr.b r52.x, r49.w, 16
 53[465000ce_00ce00c7] mull.u r51.z, r49.w, r51.z
 54[465000d0_00d01008] mull.u r52.x, c2.x, r52.x
 55[46d000ce_201000ce] shl.b r51.z, r51.z, 16
 56[46d000d0_201000d0] shl.b r52.x, r52.x, 16
 57[421000ce_00cf00ce] add.u r51.z, r51.z, r51.w
 58[421000d0_00ce00d0] add.u r52.x, r52.x, r51.z
 59[421000d0_00c800d0] add.u r52.x, r52.x, r50.x
 60[202cc00f_00000004] mov.u32u32 r3.w, c1.x
 61[202cc010_00000005] mov.u32u32 r4.x, c1.y
 62[4650000e_10080000] mull.u r3.z, r0.x, c2.x
 63[202cc011_00000000] mov.u32u32 r4.y, c0.x
 64[6181800e_000e0000] madsh.m16 r3.z, r0.x, r0.w, r3.z
 65[202cc012_00000001] mov.u32u32 r4.z, c0.y
 66[42101026_204100cd] (ss)add.u r9.z, r51.y, 65
 67[6180000e_000e1008] madsh.m16 r3.z, c2.x, r0.x, r3.z
 68[202cc013_00000002] mov.u32u32 r4.w, c0.z
 69[202cc014_00000003] mov.u32u32 r5.x, c0.w
 70[42100027_204500cd] add.u r9.w, r51.y, 69
 71[4210000e_00c8000e] add.u r3.z, r3.z, r50.x
 72[421000c8_200100c8] add.u r50.x, r50.x, 1
 73[200cc028_000000cd] mov.u32u32 r10.x, r51.y
 74[c0060029_04c3c04d] ldg.a.u32 r10.y, g[r3.w+(r9.z<<2)], 4
 75[4210002d_200100cd] add.u r11.y, r51.y, 1
 76[204cc016_03030303] mov.u32u32 r5.z, 0x3030303
 77[46d00015_2006000e] shl.b r5.y, r3.z, 6
 78[4210002e_200500cd] add.u r11.z, r51.y, 5
 79[c006003d_04c3c04f] ldg.a.u32 r15.y, g[r3.w+(r9.w<<2)], 4
 80[4210002f_00cd2009] add.u r11.w, 9, r51.y
 81[42100030_00cd200d] add.u r12.x, 13, r51.y
 82[c0060041_01c3c051] ldg.a.u32 r16.y, g[r3.w+(r10.x<<2)], 1
 83[42100017_20040015] add.u r5.w, r5.y, 4
 84[42100018_20080015] add.u r6.x, r5.y, 8
 85[42100019_200c0015] add.u r6.y, r5.y, 12
 86[42100031_00cd2011] add.u r12.y, 17, r51.y
 87[42100032_00cd2015] add.u r12.z, 21, r51.y
 88[42100033_00cd2019] add.u r12.w, 25, r51.y
 89[42100034_00cd201d] add.u r13.x, 29, r51.y
 90[42100035_00cd2021] add.u r13.y, 33, r51.y
 91[42100036_00cd2025] add.u r13.z, 37, r51.y
 92[42100037_00cd2029] add.u r13.w, 41, r51.y
 93[42100038_00cd202d] add.u r14.x, 45, r51.y
 94[42100039_00cd2031] add.u r14.y, 49, r51.y
 95[4210003a_00cd2035] add.u r14.z, 53, r51.y
 96[4210003b_00cd2039] add.u r14.w, 57, r51.y
 97[4210003c_00cd203d] add.u r15.x, 61, r51.y
 98[4210001a_20100015] add.u r6.z, r5.y, 16
 99[4210001b_20140015] add.u r6.w, r5.y, 20
100[4210001c_20180015] add.u r7.x, r5.y, 24
101[4210001d_201c0015] add.u r7.y, r5.y, 28
102[4210001e_20200015] add.u r7.z, r5.y, 32
103[4210001f_20240015] add.u r7.w, r5.y, 36
104[42100020_20280015] add.u r8.x, r5.y, 40
105[42100021_202c0015] add.u r8.y, r5.y, 44
106[42100022_20300015] add.u r8.z, r5.y, 48
107[42100023_20340015] add.u r8.w, r5.y, 52
108[42100024_20380015] add.u r9.x, r5.y, 56
109[42100025_203c0015] add.u r9.y, r5.y, 60
110[300cc0d1_00000029] (sy)mov.u32u32 r52.y, r10.y
111[200cc0d2_0000002a] mov.u32u32 r52.z, r10.z
112[200cc0d3_0000002b] mov.u32u32 r52.w, r10.w
113[200cc0d5_0000003d] mov.u32u32 r53.y, r15.y
114[200cc0d4_0000002c] mov.u32u32 r53.x, r11.x
115[200cc0d6_0000003e] mov.u32u32 r53.z, r15.z
116[200cc0d7_0000003f] mov.u32u32 r53.w, r15.w
117[200cc0d8_00000040] mov.u32u32 r54.x, r16.x
118[46d010d9_201000d1] (ss)shl.b r54.y, r52.y, 16
119[471000c2_201000d1] ashr.b r48.z, r52.y, 16
120[46d000da_201000d2] shl.b r54.z, r52.z, 16
121[471009c9_201000d9] (rpt1)ashr.b r50.y, (r)r54.y, 16
122[421000c9_00c200c9] add.u r50.y, r50.y, r48.z
123[421000c9_00ca00c9] add.u r50.y, r50.y, r50.z
124[46f000ca_201000d0] shr.b r50.z, r52.x, 16
125[465000ca_00ca2049] mull.u r50.z, 73, r50.z
126[465000d0_204900d0] mull.u r52.x, r52.x, 73
127[46d000ca_201000ca] shl.b r50.z, r50.z, 16
128[421000ca_00d000ca] add.u r50.z, r50.z, r52.x
129[471000c3_201000d2] ashr.b r48.w, r52.z, 16
130[46d000db_201000d3] shl.b r54.w, r52.w, 16
131[421000c9_00c300c9] add.u r50.y, r50.y, r48.w
132[471000cb_201000db] ashr.b r50.w, r54.w, 16
133[421000c9_00cb00c9] add.u r50.y, r50.y, r50.w
134[46d000d1_201000d5] shl.b r52.y, r53.y, 16
135[471000c2_201000d1] ashr.b r48.z, r52.y, 16
136[46d000d2_201000d6] shl.b r52.z, r53.z, 16
137[471000c3_201000d2] ashr.b r48.w, r52.z, 16
138[471000c4_201000d3] ashr.b r49.x, r52.w, 16
139[46d000dc_201000d4] shl.b r55.x, r53.x, 16
140[421000c9_00c400c9] add.u r50.y, r50.y, r49.x
141[471000cc_201000dc] ashr.b r51.x, r55.x, 16
142[421000c9_00cc00c9] add.u r50.y, r50.y, r51.x
143[471000c5_201000d4] ashr.b r49.y, r53.x, 16
144[47100ad9_201000d5] (rpt2)ashr.b r54.y, (r)r53.y, 16
145[46d000d3_201000d7] shl.b r52.w, r53.w, 16
146[471000dc_201000d8] ashr.b r55.x, r54.x, 16
147[421000c9_00c500c9] add.u r50.y, r50.y, r49.y
148[46d000d4_201000d8] shl.b r53.x, r54.x, 16
149[471000c4_201000d3] ashr.b r49.x, r52.w, 16
150[421000c9_00c200c9] add.u r50.y, r50.y, r48.z
151[471000c5_201000d4] ashr.b r49.y, r53.x, 16
152[421000c9_00d900c9] add.u r50.y, r50.y, r54.y
153[421000c9_00c300c9] add.u r50.y, r50.y, r48.w
154[421000c9_00da00c9] add.u r50.y, r50.y, r54.z
155[421000c9_00c400c9] add.u r50.y, r50.y, r49.x
156[421000c9_00db00c9] add.u r50.y, r50.y, r54.w
157[421000c9_00c500c9] add.u r50.y, r50.y, r49.y
158[421000c9_00dc00c9] add.u r50.y, r50.y, r55.x
159[42101042_204100ca] (ss)add.u r16.z, r50.z, 65
160[42100043_204500ca] add.u r16.w, r50.z, 69
161[200cc044_000000ca] mov.u32u32 r17.x, r50.z
162[42100045_200100ca] add.u r17.y, r50.z, 1
163[42100046_200500ca] add.u r17.z, r50.z, 5
164[42100047_00ca2009] add.u r17.w, 9, r50.z
165[42100048_00ca200d] add.u r18.x, 13, r50.z
166[c0060049_04c3c085] ldg.a.u32 r18.y, g[r3.w+(r16.z<<2)], 4
167[4210004d_00ca2011] add.u r19.y, 17, r50.z
168[c0060059_04c3c087] ldg.a.u32 r22.y, g[r3.w+(r16.w<<2)], 4
169[4210004e_00ca2015] add.u r19.z, 21, r50.z
170[c006005d_01c3c089] ldg.a.u32 r23.y, g[r3.w+(r17.x<<2)], 1
171[c006005e_04c4601d] ldg.a.u32 r23.z, g[r4.y+(r3.z<<4)], 4
172[c0060062_04c4c02b] ldg.a.u32 r24.z, g[r4.w+(r5.y<<2)], 4
173[c0060066_04c4c02f] ldg.a.u32 r25.z, g[r4.w+(r5.w<<2)], 4
174[c006006a_04c4c031] ldg.a.u32 r26.z, g[r4.w+(r6.x<<2)], 4
175[c006006e_04c4c033] ldg.a.u32 r27.z, g[r4.w+(r6.y<<2)], 4
176[c0060072_04c3c05b] ldg.a.u32 r28.z, g[r3.w+(r11.y<<2)], 4
177[4210004f_00ca2019] add.u r19.w, 25, r50.z
178[c0060076_04c3c08b] ldg.a.u32 r29.z, g[r3.w+(r17.y<<2)], 4
179[42100050_00ca201d] add.u r20.x, 29, r50.z
180[42100051_00ca2021] add.u r20.y, 33, r50.z
181[42100052_00ca2025] add.u r20.z, 37, r50.z
182[42100053_00ca2029] add.u r20.w, 41, r50.z
183[42100054_00ca202d] add.u r21.x, 45, r50.z
184[42100055_00ca2031] add.u r21.y, 49, r50.z
185[42100056_00ca2035] add.u r21.z, 53, r50.z
186[42100057_00ca2039] add.u r21.w, 57, r50.z
187[42100058_00ca203d] add.u r22.x, 61, r50.z
188[5390007a_10200062] (sy)and.b r30.z, r24.z, c8.x
189[200cc0cb_00000049] mov.u32u32 r50.w, r18.y
190[200cc0d1_0000005b] mov.u32u32 r52.y, r22.w
191[200cc0cf_00000059] mov.u32u32 r51.w, r22.y
192[200cc0d0_0000005a] mov.u32u32 r52.x, r22.z
193[200cc0d2_0000005c] mov.u32u32 r52.z, r23.x
194[200cc0cc_0000004a] mov.u32u32 r51.x, r18.z
195[200cc0cd_0000004b] mov.u32u32 r51.y, r18.w
196[200cc0ce_0000004c] mov.u32u32 r51.z, r19.x
197[200cc001_00000072] mov.u32u32 r0.y, r28.z
198[200cc011_00000076] mov.u32u32 r4.y, r29.z
199[6431047e_00163002] shrm r31.z, 2, r24.z, r5.z
200[43900026_10200066] and.b r9.z, r25.z, c8.x
201[66bd0001_00046001] dp2acc.mixed.low r0.y, r0.y, r30.z, r1.x
202[66bd0002_00046011] dp2acc.mixed.low r0.z, r4.y, r30.z, r1.x
203[46d010d3_201000cb] (ss)shl.b r52.w, r50.w, 16
204[471000d7_201000cb] ashr.b r53.w, r50.w, 16
205[46d000c4_201000d1] shl.b r49.x, r52.y, 16
206[46d000c2_201000cf] shl.b r48.z, r51.w, 16
207[471000ca_201000cf] ashr.b r50.z, r51.w, 16
208[46d000c3_201000d0] shl.b r48.w, r52.x, 16
209[46d000c5_201000d2] shl.b r49.y, r52.z, 16
210[46d000d4_201000cc] shl.b r53.x, r51.x, 16
211[471000d8_201000cc] ashr.b r54.x, r51.x, 16
212[46d000d5_201000cd] shl.b r53.y, r51.y, 16
213[471000d9_201000cd] ashr.b r54.y, r51.y, 16
214[46d000d6_201000ce] shl.b r53.z, r51.z, 16
215[471000da_201000ce] ashr.b r54.z, r51.z, 16
216[471000db_201000d3] ashr.b r54.w, r52.w, 16
217[471000cb_201000d0] ashr.b r50.w, r52.x, 16
218[471000dc_201000d4] ashr.b r55.x, r53.x, 16
219[471000cc_201000d1] ashr.b r51.x, r52.y, 16
220[471000dd_201000d5] ashr.b r55.y, r53.y, 16
221[471000cd_201000d2] ashr.b r51.y, r52.z, 16
222[471000de_201000d6] ashr.b r55.z, r53.z, 16
223[421000db_00d700db] add.u r54.w, r54.w, r53.w
224[47100bd3_201000c2] (rpt3)ashr.b r52.w, (r)r48.z, 16
225[421000db_00dc00db] add.u r54.w, r54.w, r55.x
226[421000db_00d800db] add.u r54.w, r54.w, r54.x
227[421000db_00dd00db] add.u r54.w, r54.w, r55.y
228[421000db_00d900db] add.u r54.w, r54.w, r54.y
229[421000db_00de00db] add.u r54.w, r54.w, r55.z
230[421000db_00da00db] add.u r54.w, r54.w, r54.z
231[421000db_00d300db] add.u r54.w, r54.w, r52.w
232[421000db_00ca00db] add.u r54.w, r54.w, r50.z
233[421000db_00d400db] add.u r54.w, r54.w, r53.x
234[421000db_00cb00db] add.u r54.w, r54.w, r50.w
235[421000db_00d500db] add.u r54.w, r54.w, r53.y
236[421000db_00cc00db] add.u r54.w, r54.w, r51.x
237[421000db_00d600db] add.u r54.w, r54.w, r53.z
238[421000db_00cd00db] add.u r54.w, r54.w, r51.y
239[200cc011_00000076] mov.u32u32 r4.y, r29.z
240[4390003d_1020006a] and.b r15.y, r26.z, c8.x
241[66bd0001_40016072] dp2acc.mixed.high r0.y, r28.z, r30.z, r0.y
242[6433042a_00163002] shrm r10.z, 2, r25.z, r5.z
243[66bd007a_40026011] dp2acc.mixed.high r30.z, r4.y, r30.z, r0.z
244[200cc011_00000072] mov.u32u32 r4.y, r28.z
245[66bf0001_00016073] dp2acc.mixed.low r0.y, r28.w, r31.z, r0.y
246[43900049_1020006e] and.b r18.y, r27.z, c8.x
247[66bf007a_007a6077] dp2acc.mixed.low r30.z, r29.w, r31.z, r30.z
248[6693002c_00046011] dp2acc.mixed.low r11.x, r4.y, r9.z, r1.x
249[66bf0001_40016073] dp2acc.mixed.high r0.y, r28.w, r31.z, r0.y
250[200cc011_00000072] mov.u32u32 r4.y, r28.z
251[66bf007e_407a6077] dp2acc.mixed.high r31.z, r29.w, r31.z, r30.z
252[c006007a_04c3c05d] ldg.a.u32 r30.z, g[r3.w+(r11.z<<2)], 4
253[669e8044_00046072] dp2acc.mixed.low r17.x, r28.z, r15.y, r1.x
254[64350442_00163002] shrm r16.z, 2, r26.z, r5.z
255[6693002c_402c6011] dp2acc.mixed.high r11.x, r4.y, r9.z, r11.x
256[66a4805b_00046072] dp2acc.mixed.low r22.w, r28.z, r18.y, r1.x
257[669e8044_40446072] dp2acc.mixed.high r17.x, r28.z, r15.y, r17.x
258[6433042b_00163004] shrm r10.w, 4, r25.z, r5.z
259[6695002c_002c6073] dp2acc.mixed.low r11.x, r28.w, r10.z, r11.x
260[64370459_00163002] shrm r22.y, 2, r27.z, r5.z
261[66a10044_00446073] dp2acc.mixed.low r17.x, r28.w, r16.z, r17.x
262[66a48072_405b6072] dp2acc.mixed.high r28.z, r28.z, r18.y, r22.w
263[6695002c_402c6073] dp2acc.mixed.high r11.x, r28.w, r10.z, r11.x
264[64350443_00163004] shrm r16.w, 4, r26.z, r5.z
265[66a10044_40446073] dp2acc.mixed.high r17.x, r28.w, r16.z, r17.x
266[66ac8072_00726073] dp2acc.mixed.low r28.z, r28.w, r22.y, r28.z
267[6695802c_002c6074] dp2acc.mixed.low r11.x, r29.x, r10.w, r11.x
268[6431047f_00163004] shrm r31.w, 4, r24.z, r5.z
269[6437045a_00163004] shrm r22.z, 4, r27.z, r5.z
270[200cc011_00000076] mov.u32u32 r4.y, r29.z
271[64330466_00163006] shrm r25.z, 6, r25.z, r5.z
272[66a18044_00446074] dp2acc.mixed.low r17.x, r29.x, r16.w, r17.x
273[66ac8073_40726073] dp2acc.mixed.high r28.w, r28.w, r22.y, r28.z
274[6695802c_402c6074] dp2acc.mixed.high r11.x, r29.x, r10.w, r11.x
275[669e8045_00046076] dp2acc.mixed.low r17.y, r29.z, r15.y, r1.x
276[66a4805c_00046076] dp2acc.mixed.low r23.x, r29.z, r18.y, r1.x
277[6435046a_00163006] shrm r26.z, 6, r26.z, r5.z
278[66bf8001_00016074] dp2acc.mixed.low r0.y, r29.x, r31.w, r0.y
279[6693002d_00046011] dp2acc.mixed.low r11.y, r4.y, r9.z, r1.x
280[66a18044_40446074] dp2acc.mixed.high r17.x, r29.x, r16.w, r17.x
281[66ad0073_00736074] dp2acc.mixed.low r28.w, r29.x, r22.z, r28.w
282[66b3002c_002c6075] dp2acc.mixed.low r11.x, r29.y, r25.z, r11.x
283[4390003e_10200067] and.b r15.z, r25.w, c8.x
284[64310462_00163006] shrm r24.z, 6, r24.z, r5.z
285[6437046e_00163006] shrm r27.z, 6, r27.z, r5.z
286[669e803d_40456076] dp2acc.mixed.high r15.y, r29.z, r15.y, r17.y
287[66bf8001_40016074] dp2acc.mixed.high r0.y, r29.x, r31.w, r0.y
288[66930026_402d6076] dp2acc.mixed.high r9.z, r29.z, r9.z, r11.y
289[66b50044_00446075] dp2acc.mixed.low r17.x, r29.y, r26.z, r17.x
290[66b3002c_402c6075] dp2acc.mixed.high r11.x, r29.y, r25.z, r11.x
291[66ad0074_40736074] dp2acc.mixed.high r29.x, r29.x, r22.z, r28.w
292[66a48076_405c6076] dp2acc.mixed.high r29.z, r29.z, r18.y, r23.x
293[4390004a_1020006b] and.b r18.z, r26.w, c8.x
294[66a1003d_003d6077] dp2acc.mixed.low r15.y, r29.w, r16.z, r15.y
295[66b10001_00016075] dp2acc.mixed.low r0.y, r29.y, r24.z, r0.y
296[66950026_00266077] dp2acc.mixed.low r9.z, r29.w, r10.z, r9.z
297[66b50044_40446075] dp2acc.mixed.high r17.x, r29.y, r26.z, r17.x
298[66b70074_00746075] dp2acc.mixed.low r29.x, r29.y, r27.z, r29.x
299[66ac8076_00766077] dp2acc.mixed.low r29.z, r29.w, r22.y, r29.z
300[43900027_10200063] and.b r9.w, r24.w, c8.x
301[4390005b_1020006f] and.b r22.w, r27.w, c8.x
302[66a10042_403d6077] dp2acc.mixed.high r16.z, r29.w, r16.z, r15.y
303[66b10001_40016075] dp2acc.mixed.high r0.y, r29.y, r24.z, r0.y
304[6695002a_40266077] dp2acc.mixed.high r10.z, r29.w, r10.z, r9.z
305[66b70075_40746075] dp2acc.mixed.high r29.y, r29.y, r27.z, r29.x
306[66ac8077_40766077] dp2acc.mixed.high r29.w, r29.w, r22.y, r29.z
307[66bf807e_007e6078] dp2acc.mixed.low r31.z, r30.x, r31.w, r31.z
308[66a18042_00426078] dp2acc.mixed.low r16.z, r30.x, r16.w, r16.z
309[6695802a_002a6078] dp2acc.mixed.low r10.z, r30.x, r10.w, r10.z
310[66ad0077_00776078] dp2acc.mixed.low r29.w, r30.x, r22.z, r29.w
311[6437845c_00163002] shrm r23.x, 2, r27.w, r5.z
312[64358459_00163002] shrm r22.y, 2, r26.w, r5.z
313[66bf807f_407e6078] dp2acc.mixed.high r31.w, r30.x, r31.w, r31.z
314[66a18043_40426078] dp2acc.mixed.high r16.w, r30.x, r16.w, r16.z
315[6695802b_402a6078] dp2acc.mixed.high r10.w, r30.x, r10.w, r10.z
316[64338442_00163002] shrm r16.z, 2, r25.w, r5.z
317[66ad0078_40776078] dp2acc.mixed.high r30.x, r30.x, r22.z, r29.w
318[6431842a_00163002] shrm r10.z, 2, r24.w, r5.z
319[66b1007f_007f6079] dp2acc.mixed.low r31.w, r30.y, r24.z, r31.w
320[66b50043_00436079] dp2acc.mixed.low r16.w, r30.y, r26.z, r16.w
321[66b3002b_002b6079] dp2acc.mixed.low r10.w, r30.y, r25.z, r10.w
322[66b70078_00786079] dp2acc.mixed.low r30.x, r30.y, r27.z, r30.x
323[6435845a_00163004] shrm r22.z, 4, r26.w, r5.z
324[66b10062_407f6079] dp2acc.mixed.high r24.z, r30.y, r24.z, r31.w
325[66b5006a_40436079] dp2acc.mixed.high r26.z, r30.y, r26.z, r16.w
326[66b30066_402b6079] dp2acc.mixed.high r25.z, r30.y, r25.z, r10.w
327[64338443_00163004] shrm r16.w, 4, r25.w, r5.z
328[66b70079_40786079] dp2acc.mixed.high r30.y, r30.y, r27.z, r30.x
329[6431842b_00163004] shrm r10.w, 4, r24.w, r5.z
330[6437846e_00163004] shrm r27.z, 4, r27.w, r5.z
331[6435846b_00163006] shrm r26.w, 6, r26.w, r5.z
332[64338467_00163006] shrm r25.w, 6, r25.w, r5.z
333[64318463_00163006] shrm r24.w, 6, r24.w, r5.z
334[6437846f_00163006] shrm r27.w, 6, r27.w, r5.z
335[4390003f_10200068] and.b r15.w, r26.x, c8.x
336[4390004b_1020006c] and.b r18.w, r27.x, c8.x
337[64340474_00163002] shrm r29.x, 2, r26.x, r5.z
338[64360477_00163002] shrm r29.w, 2, r27.x, r5.z
339[64340476_00163004] shrm r29.z, 4, r26.x, r5.z
340[64360478_00163004] shrm r30.x, 4, r27.x, r5.z
341[300cc049_0000007a] (sy)mov.u32u32 r18.y, r30.z
342[66938001_0001607a] dp2acc.mixed.low r0.y, r30.z, r9.w, r0.y
343[66ad8075_0075607a] dp2acc.mixed.low r29.y, r30.z, r22.w, r29.y
344[64340468_00163006] shrm r26.x, 6, r26.x, r5.z
345[669f002c_002c6049] dp2acc.mixed.low r11.x, r18.y, r15.z, r11.x
346[200cc049_0000007a] mov.u32u32 r18.y, r30.z
347[66938001_4001607a] dp2acc.mixed.high r0.y, r30.z, r9.w, r0.y
348[6436046c_00163006] shrm r27.x, 6, r27.x, r5.z
349[43900028_10200064] and.b r10.x, r25.x, c8.x
350[66a50044_00446049] dp2acc.mixed.low r17.x, r18.y, r18.z, r17.x
351[200cc049_0000007a] mov.u32u32 r18.y, r30.z
352[66950001_0001607b] dp2acc.mixed.low r0.y, r30.w, r10.z, r0.y
353[64320472_00163002] shrm r28.z, 2, r25.x, r5.z
354[4390007e_10200070] and.b r31.z, r28.x, c8.x
355[669f002c_402c6049] dp2acc.mixed.high r11.x, r18.y, r15.z, r11.x
356[200cc049_0000007a] mov.u32u32 r18.y, r30.z
357[66ad807a_4075607a] dp2acc.mixed.high r30.z, r30.z, r22.w, r29.y
358[66950001_4001607b] dp2acc.mixed.high r0.y, r30.w, r10.z, r0.y
359[66a1002c_002c607b] dp2acc.mixed.low r11.x, r30.w, r16.z, r11.x
360[66a50044_40446049] dp2acc.mixed.high r17.x, r18.y, r18.z, r17.x
361[66ae007a_007a607b] dp2acc.mixed.low r30.z, r30.w, r23.x, r30.z
362[200cc049_0000007c] mov.u32u32 r18.y, r31.x
363[66a1002c_402c607b] dp2acc.mixed.high r11.x, r30.w, r16.z, r11.x
364[66ac8044_0044607b] dp2acc.mixed.low r17.x, r30.w, r22.y, r17.x
365[66958001_0001607c] dp2acc.mixed.low r0.y, r31.x, r10.w, r0.y
366[64320473_00163004] shrm r28.w, 4, r25.x, r5.z
367[66a1802c_002c607c] dp2acc.mixed.low r11.x, r31.x, r16.w, r11.x
368[66ac8044_4044607b] dp2acc.mixed.high r17.x, r30.w, r22.y, r17.x
369[66ae007b_407a607b] dp2acc.mixed.high r30.w, r30.w, r23.x, r30.z
370[66958001_4001607c] dp2acc.mixed.high r0.y, r31.x, r10.w, r0.y
371[66a1802c_402c607c] dp2acc.mixed.high r11.x, r31.x, r16.w, r11.x
372[66ad0044_00446049] dp2acc.mixed.low r17.x, r18.y, r22.z, r17.x
373[66b7007b_007b607c] dp2acc.mixed.low r30.w, r31.x, r27.z, r30.w
374[200cc049_0000007c] mov.u32u32 r18.y, r31.x
375[200cc07a_0000007d] mov.u32u32 r30.z, r31.y
376[66b3802c_002c607d] dp2acc.mixed.low r11.x, r31.y, r25.w, r11.x
377[66b7007c_407b607c] dp2acc.mixed.high r31.x, r31.x, r27.z, r30.w
378[66ad0044_40446049] dp2acc.mixed.high r17.x, r18.y, r22.z, r17.x
379[66b18001_0001607a] dp2acc.mixed.low r0.y, r30.z, r24.w, r0.y
380[200cc07a_0000007d] mov.u32u32 r30.z, r31.y
381[66b7807c_007c607d] dp2acc.mixed.low r31.x, r31.y, r27.w, r31.x
382[66b58044_0044607d] dp2acc.mixed.low r17.x, r31.y, r26.w, r17.x
383[66b3802c_402c607d] dp2acc.mixed.high r11.x, r31.y, r25.w, r11.x
384[200cc049_00000079] mov.u32u32 r18.y, r30.y
385[66b18001_4001607a] dp2acc.mixed.high r0.y, r30.z, r24.w, r0.y
386[66b58044_4044607d] dp2acc.mixed.high r17.x, r31.y, r26.w, r17.x
387[66b7807d_407c607d] dp2acc.mixed.high r31.y, r31.y, r27.w, r31.x
388[c0060079_04c3c08d] ldg.a.u32 r30.y, g[r3.w+(r17.z<<2)], 4
389[64320464_00163006] shrm r25.x, 6, r25.x, r5.z
390[6438047f_00163002] shrm r31.w, 2, r28.x, r5.z
391[43900040_10200069] and.b r16.x, r26.y, c8.x
392[64380402_00163004] shrm r0.z, 4, r28.x, r5.z
393[43900029_10200065] and.b r10.y, r25.y, c8.x
394[4390004c_1020006d] and.b r19.x, r27.y, c8.x
395[64380470_00163006] shrm r28.x, 6, r28.x, r5.z
396[6432840e_00163002] shrm r3.z, 2, r25.y, r5.z
397[43900019_10200071] and.b r6.y, r28.y, c8.x
398[64368417_00163002] shrm r5.w, 2, r27.y, r5.z
399[64328411_00163004] shrm r4.y, 4, r25.y, r5.z
400[64348412_00163002] shrm r4.z, 2, r26.y, r5.z
401[64388426_00163002] shrm r9.z, 2, r28.y, r5.z
402[64368418_00163004] shrm r6.x, 4, r27.y, r5.z
403[64328465_00163006] shrm r25.y, 6, r25.y, r5.z
404[64348415_00163004] shrm r5.y, 4, r26.y, r5.z
405[6438842d_00163004] shrm r11.y, 4, r28.y, r5.z
406[6436846d_00163006] shrm r27.y, 6, r27.y, r5.z
407[64348469_00163006] shrm r26.y, 6, r26.y, r5.z
408[64388471_00163006] shrm r28.y, 6, r28.y, r5.z
409[4070002e_0041005e] mul.f r11.z, r23.z, r16.y
410[40700045_00410060] mul.f r17.y, r24.x, r16.y
411[4070003d_0041005f] mul.f r15.y, r23.w, r16.y
412[4070005e_005d005e] mul.f r23.z, r23.z, r23.y
413[40700060_005d0060] mul.f r24.x, r24.x, r23.y
414[4070005f_005d005f] mul.f r23.w, r23.w, r23.y
415[40700041_00410061] mul.f r16.y, r24.y, r16.y
416[40700061_005d0061] mul.f r24.y, r24.y, r23.y
417[76a5006a_006a6079] (sy)dp2acc.mixed.low r26.z, r30.y, r18.z, r26.z
418[66938062_00626079] dp2acc.mixed.low r24.z, r30.y, r9.w, r24.z
419[200cc046_00000079] mov.u32u32 r17.z, r30.y
420[669f0066_00666079] dp2acc.mixed.low r25.z, r30.y, r15.z, r25.z
421[66a5004a_406a6079] dp2acc.mixed.high r18.z, r30.y, r18.z, r26.z
422[66938027_40626079] dp2acc.mixed.high r9.w, r30.y, r9.w, r24.z
423[66ad8049_00496046] dp2acc.mixed.low r18.y, r17.z, r22.w, r18.y
424[200cc046_00000079] mov.u32u32 r17.z, r30.y
425[66ac804a_004a607a] dp2acc.mixed.low r18.z, r30.z, r22.y, r18.z
426[669f003e_40666079] dp2acc.mixed.high r15.z, r30.y, r15.z, r25.z
427[66950027_0027607a] dp2acc.mixed.low r9.w, r30.z, r10.z, r9.w
428[66ad8079_40496046] dp2acc.mixed.high r30.y, r17.z, r22.w, r18.y
429[66ac8859_404a607a] (nop1) dp2acc.mixed.high r22.y, r30.z, r22.y, r18.z
430[6695002a_4027607a] dp2acc.mixed.high r10.z, r30.z, r10.z, r9.w
431[66ae0079_0079607a] dp2acc.mixed.low r30.y, r30.z, r23.x, r30.y
432[66ad0059_0059607b] dp2acc.mixed.low r22.y, r30.w, r22.z, r22.y
433[200cc027_0000007a] mov.u32u32 r9.w, r30.z
434[6695882a_002a607b] (nop1) dp2acc.mixed.low r10.z, r30.w, r10.w, r10.z
435[66ad005a_4059607b] dp2acc.mixed.high r22.z, r30.w, r22.z, r22.y
436[66a1003e_003e6027] dp2acc.mixed.low r15.z, r9.w, r16.z, r15.z
437[200cc027_0000007a] mov.u32u32 r9.w, r30.z
438[66ae007a_4079607a] dp2acc.mixed.high r30.z, r30.z, r23.x, r30.y
439[66b5805a_005a607c] dp2acc.mixed.low r22.z, r31.x, r26.w, r22.z
440[6695802b_402a607b] dp2acc.mixed.high r10.w, r30.w, r10.w, r10.z
441[66a10042_403e6027] dp2acc.mixed.high r16.z, r9.w, r16.z, r15.z
442[66b7007a_007a607b] dp2acc.mixed.low r30.z, r30.w, r27.z, r30.z
443[66b5806b_405a607c] dp2acc.mixed.high r26.w, r31.x, r26.w, r22.z
444[c0060059_04c3c05f] ldg.a.u32 r22.y, g[r3.w+(r11.w<<2)], 4
445[66b1802b_002b607c] dp2acc.mixed.low r10.w, r31.x, r24.w, r10.w
446[66a18042_0042e07b] (nop2) dp2acc.mixed.low r16.z, r30.w, r16.w, r16.z
447[66b18063_402b607c] dp2acc.mixed.high r24.w, r31.x, r24.w, r10.w
448[66a18043_4042607b] dp2acc.mixed.high r16.w, r30.w, r16.w, r16.z
449[66b7007b_407ae07b] (nop2) dp2acc.mixed.high r30.w, r30.w, r27.z, r30.z
450[66b38043_0043607c] dp2acc.mixed.low r16.w, r31.x, r25.w, r16.w
451[66b7807b_007be07c] (nop2) dp2acc.mixed.low r30.w, r31.x, r27.w, r30.w
452[66b38067_4043607c] dp2acc.mixed.high r25.w, r31.x, r25.w, r16.w
453[66b7807c_407b607c] dp2acc.mixed.high r31.x, r31.x, r27.w, r30.w
454[769f802c_002c6059] (sy)dp2acc.mixed.low r11.x, r22.y, r15.w, r11.x
455[66a58044_00446059] dp2acc.mixed.low r17.x, r22.y, r18.w, r17.x
456[200cc027_0000005a] mov.u32u32 r9.w, r22.z
457[66940001_00016059] dp2acc.mixed.low r0.y, r22.y, r10.x, r0.y
458[669f802c_402c6059] dp2acc.mixed.high r11.x, r22.y, r15.w, r11.x
459[66a58044_40446059] dp2acc.mixed.high r17.x, r22.y, r18.w, r17.x
460[200cc02a_0000005b] mov.u32u32 r10.z, r22.w
461[66940001_40016059] dp2acc.mixed.high r0.y, r22.y, r10.x, r0.y
462[66ba002c_002c6027] dp2acc.mixed.low r11.x, r9.w, r29.x, r11.x
463[200cc027_0000005a] mov.u32u32 r9.w, r22.z
464[66bb8044_0044605a] dp2acc.mixed.low r17.x, r22.z, r29.w, r17.x
465[66b90001_0001605a] dp2acc.mixed.low r0.y, r22.z, r28.z, r0.y
466[66bf007d_007d6059] dp2acc.mixed.low r31.y, r22.y, r31.z, r31.y
467[66ba002c_402c6027] dp2acc.mixed.high r11.x, r9.w, r29.x, r11.x
468[66bb8044_4044605a] dp2acc.mixed.high r17.x, r22.z, r29.w, r17.x
469[200cc027_0000005c] mov.u32u32 r9.w, r23.x
470[66b90001_4001605a] dp2acc.mixed.high r0.y, r22.z, r28.z, r0.y
471[66bb002c_002c605b] dp2acc.mixed.low r11.x, r22.w, r29.z, r11.x
472[66bc0044_0044605b] dp2acc.mixed.low r17.x, r22.w, r30.x, r17.x
473[66bf0059_407d6059] dp2acc.mixed.high r22.y, r22.y, r31.z, r31.y
474[66b98001_0001602a] dp2acc.mixed.low r0.y, r10.z, r28.w, r0.y
475[66bb002c_402c605b] dp2acc.mixed.high r11.x, r22.w, r29.z, r11.x
476[66bc0044_4044605b] dp2acc.mixed.high r17.x, r22.w, r30.x, r17.x
477[200cc02a_0000005b] mov.u32u32 r10.z, r22.w
478[66bf8059_0059605a] dp2acc.mixed.low r22.y, r22.z, r31.w, r22.y
479[66b4002c_002c6027] dp2acc.mixed.low r11.x, r9.w, r26.x, r11.x
480[200cc027_0000005c] mov.u32u32 r9.w, r23.x
481[66b98001_4001602a] dp2acc.mixed.high r0.y, r10.z, r28.w, r0.y
482[66bf885a_4059605a] (nop1) dp2acc.mixed.high r22.z, r22.z, r31.w, r22.y
483[66b60044_00446027] dp2acc.mixed.low r17.x, r9.w, r27.x, r17.x
484[200cc027_0000005c] mov.u32u32 r9.w, r23.x
485[66b20001_0001605c] dp2acc.mixed.low r0.y, r23.x, r25.x, r0.y
486[6681085a_005a605b] (nop1) dp2acc.mixed.low r22.z, r22.w, r0.z, r22.z
487[66b4002c_402c6027] dp2acc.mixed.high r11.x, r9.w, r26.x, r11.x
488[200cc027_0000005c] mov.u32u32 r9.w, r23.x
489[66b20001_4001605c] dp2acc.mixed.high r0.y, r23.x, r25.x, r0.y
490[6681085b_405a605b] (nop1) dp2acc.mixed.high r22.w, r22.w, r0.z, r22.z
491[66b60044_40446027] dp2acc.mixed.high r17.x, r9.w, r27.x, r17.x
492[200cc027_00000048] mov.u32u32 r9.w, r18.x
493[c0060046_04c3c08f] ldg.a.u32 r17.z, g[r3.w+(r17.w<<2)], 4
494[66b8085b_005be05c] (nop3) dp2acc.mixed.low r22.w, r23.x, r28.x, r22.w
495[66b8005c_405b605c] dp2acc.mixed.high r23.x, r23.x, r28.x, r22.w
496[76940063_00636046] (sy)dp2acc.mixed.low r24.w, r17.z, r10.x, r24.w
497[669f8067_00676046] dp2acc.mixed.low r25.w, r17.z, r15.w, r25.w
498[66a5806b_006b6046] dp2acc.mixed.low r26.w, r17.z, r18.w, r26.w
499[200cc02b_00000046] mov.u32u32 r10.w, r17.z
500[66940028_40636046] dp2acc.mixed.high r10.x, r17.z, r10.x, r24.w
501[669f803f_40676046] dp2acc.mixed.high r15.w, r17.z, r15.w, r25.w
502[66a5804b_406b6046] dp2acc.mixed.high r18.w, r17.z, r18.w, r26.w
503[66bf007c_007c602b] dp2acc.mixed.low r31.x, r10.w, r31.z, r31.x
504[66b90028_00286047] dp2acc.mixed.low r10.x, r17.w, r28.z, r10.x
505[66ba003f_003f6047] dp2acc.mixed.low r15.w, r17.w, r29.x, r15.w
506[200cc02b_00000046] mov.u32u32 r10.w, r17.z
507[00000000_00000000] nop
508[66b90072_40286047] dp2acc.mixed.high r28.z, r17.w, r28.z, r10.x
509[200cc028_00000047] mov.u32u32 r10.x, r17.w
510[66ba0074_403f6047] dp2acc.mixed.high r29.x, r17.w, r29.x, r15.w
511[66bf0046_407c602b] dp2acc.mixed.high r17.z, r10.w, r31.z, r31.x
512[66b98072_00726048] dp2acc.mixed.low r28.z, r18.x, r28.w, r28.z
513[66bb804b_004b6028] dp2acc.mixed.low r18.w, r10.x, r29.w, r18.w
514[200cc028_00000047] mov.u32u32 r10.x, r17.w
515[200cc02b_00000048] mov.u32u32 r10.w, r18.x
516[66b98073_40726048] dp2acc.mixed.high r28.w, r18.x, r28.w, r28.z
517[66bf8046_00466047] dp2acc.mixed.low r17.z, r17.w, r31.w, r17.z
518[66bb8077_404b6028] dp2acc.mixed.high r29.w, r10.x, r29.w, r18.w
519[66bb0074_0074602b] dp2acc.mixed.low r29.x, r10.w, r29.z, r29.x
520[200cc02b_00000048] mov.u32u32 r10.w, r18.x
521[66b20073_00736049] dp2acc.mixed.low r28.w, r18.y, r25.x, r28.w
522[66bc0077_00776048] dp2acc.mixed.low r29.w, r18.x, r30.x, r29.w
523[66bf8047_40466047] dp2acc.mixed.high r17.w, r17.w, r31.w, r17.z
524[66bb0076_4074602b] dp2acc.mixed.high r29.z, r10.w, r29.z, r29.x
525[66b20064_40736049] dp2acc.mixed.high r25.x, r18.y, r25.x, r28.w
526[c0060072_04c3c061] ldg.a.u32 r28.z, g[r3.w+(r12.x<<2)], 4
527[66bc0078_40776048] dp2acc.mixed.high r30.x, r18.x, r30.x, r29.w
528[66810047_00476048] dp2acc.mixed.low r17.w, r18.x, r0.z, r17.w
529[66b40876_00766049] (nop1) dp2acc.mixed.low r29.z, r18.y, r26.x, r29.z
530[66b60078_00786049] dp2acc.mixed.low r30.x, r18.y, r27.x, r30.x
531[66810048_40476048] dp2acc.mixed.high r18.x, r18.x, r0.z, r17.w
532[66b40868_40766049] (nop1) dp2acc.mixed.high r26.x, r18.y, r26.x, r29.z
533[66b6006c_40786049] dp2acc.mixed.high r27.x, r18.y, r27.x, r30.x
534[c0060076_04c3c04f] ldg.a.u32 r29.z, g[r3.w+(r9.w<<2)], 4
535[c006007a_04c4c035] ldg.a.u32 r30.z, g[r4.w+(r6.z<<2)], 4
536[66b80848_0048e049] (nop3) dp2acc.mixed.low r18.x, r18.y, r28.x, r18.x
537[66b80049_40486049] dp2acc.mixed.high r18.y, r18.y, r28.x, r18.x
538[300cc02b_00000072] (sy)mov.u32u32 r10.w, r28.z
539[200cc027_00000076] mov.u32u32 r9.w, r29.z
540[66948001_00016072] dp2acc.mixed.low r0.y, r28.z, r10.y, r0.y
541[66948064_00646076] dp2acc.mixed.low r25.x, r29.z, r10.y, r25.x
542[66a0002c_002c602b] dp2acc.mixed.low r11.x, r10.w, r16.x, r11.x
543[200cc02b_00000072] mov.u32u32 r10.w, r28.z
544[66a00068_00686027] dp2acc.mixed.low r26.x, r9.w, r16.x, r26.x
545[200cc027_00000076] mov.u32u32 r9.w, r29.z
546[66948001_40016072] dp2acc.mixed.high r0.y, r28.z, r10.y, r0.y
547[66a60044_0044602b] dp2acc.mixed.low r17.x, r10.w, r19.x, r17.x
548[200cc02b_00000072] mov.u32u32 r10.w, r28.z
549[668c805c_005c6072] dp2acc.mixed.low r23.x, r28.z, r6.y, r23.x
550[66870001_00016073] dp2acc.mixed.low r0.y, r28.w, r3.z, r0.y
551[668c8049_00496076] dp2acc.mixed.low r18.y, r29.z, r6.y, r18.y
552[66a0002c_402c602b] dp2acc.mixed.high r11.x, r10.w, r16.x, r11.x
553[66a00040_40686027] dp2acc.mixed.high r16.x, r9.w, r16.x, r26.x
554[200cc027_00000076] mov.u32u32 r9.w, r29.z
555[200cc02b_00000072] mov.u32u32 r10.w, r28.z
556[66948029_40646076] dp2acc.mixed.high r10.y, r29.z, r10.y, r25.x
557[66870001_40016073] dp2acc.mixed.high r0.y, r28.w, r3.z, r0.y
558[66a6006c_006c6027] dp2acc.mixed.low r27.x, r9.w, r19.x, r27.x
559[200cc027_00000076] mov.u32u32 r9.w, r29.z
560[66a60044_4044602b] dp2acc.mixed.high r17.x, r10.w, r19.x, r17.x
561[668c8072_405c6072] dp2acc.mixed.high r28.z, r28.z, r6.y, r23.x
562[66870029_00296077] dp2acc.mixed.low r10.y, r29.w, r3.z, r10.y
563[66a6004c_406c6027] dp2acc.mixed.high r19.x, r9.w, r19.x, r27.x
564[66888001_00016074] dp2acc.mixed.low r0.y, r29.x, r4.y, r0.y
565[668c8076_40496076] dp2acc.mixed.high r29.z, r29.z, r6.y, r18.y
566[668b8044_00446073] dp2acc.mixed.low r17.x, r28.w, r5.w, r17.x
567[668b804c_004c6077] dp2acc.mixed.low r19.x, r29.w, r5.w, r19.x
568[200cc002_00000075] mov.u32u32 r0.z, r29.y
569[6689002c_002c6073] dp2acc.mixed.low r11.x, r28.w, r4.z, r11.x
570[66890040_00406077] dp2acc.mixed.low r16.x, r29.w, r4.z, r16.x
571[200cc02b_00000074] mov.u32u32 r10.w, r29.x
572[66930072_00726073] dp2acc.mixed.low r28.z, r28.w, r9.z, r28.z
573[6687000e_40296077] dp2acc.mixed.high r3.z, r29.w, r3.z, r10.y
574[66888001_40016074] dp2acc.mixed.high r0.y, r29.x, r4.y, r0.y
575[66930076_00766077] dp2acc.mixed.low r29.z, r29.w, r9.z, r29.z
576[668b8044_40446073] dp2acc.mixed.high r17.x, r28.w, r5.w, r17.x
577[668b8017_404c6077] dp2acc.mixed.high r5.w, r29.w, r5.w, r19.x
578[6689002c_402c6073] dp2acc.mixed.high r11.x, r28.w, r4.z, r11.x
579[6688800e_000e6078] dp2acc.mixed.low r3.z, r30.x, r4.y, r3.z
580[66b28001_00016002] dp2acc.mixed.low r0.y, r0.z, r25.y, r0.y
581[668c0044_0044602b] dp2acc.mixed.low r17.x, r10.w, r6.x, r17.x
582[668c0017_00176078] dp2acc.mixed.low r5.w, r30.x, r6.x, r5.w
583[66930073_40726073] dp2acc.mixed.high r28.w, r28.w, r9.z, r28.z
584[66890012_40406077] dp2acc.mixed.high r4.z, r29.w, r4.z, r16.x
585[200cc002_00000075] mov.u32u32 r0.z, r29.y
586[200cc02b_00000074] mov.u32u32 r10.w, r29.x
587[66930077_40766077] dp2acc.mixed.high r29.w, r29.w, r9.z, r29.z
588[668a802c_002c6074] dp2acc.mixed.low r11.x, r29.x, r5.y, r11.x
589[66888011_400e6078] dp2acc.mixed.high r4.y, r30.x, r4.y, r3.z
590[66968073_00736074] dp2acc.mixed.low r28.w, r29.x, r11.y, r28.w
591[668a8012_00126078] dp2acc.mixed.low r4.z, r30.x, r5.y, r4.z
592[66b28001_40016002] dp2acc.mixed.high r0.y, r0.z, r25.y, r0.y
593[668c0044_4044602b] dp2acc.mixed.high r17.x, r10.w, r6.x, r17.x
594[66968077_00776078] dp2acc.mixed.low r29.w, r30.x, r11.y, r29.w
595[200cc002_00000079] mov.u32u32 r0.z, r30.y
596[668c0018_40176078] dp2acc.mixed.high r6.x, r30.x, r6.x, r5.w
597[668a802c_402c6074] dp2acc.mixed.high r11.x, r29.x, r5.y, r11.x
598[66b68044_00446075] dp2acc.mixed.low r17.x, r29.y, r27.y, r17.x
599[66b28011_00116002] dp2acc.mixed.low r4.y, r0.z, r25.y, r4.y
600[66b68018_00186079] dp2acc.mixed.low r6.x, r30.y, r27.y, r6.x
601[66968074_40736074] dp2acc.mixed.high r29.x, r29.x, r11.y, r28.w
602[668a8015_40126078] dp2acc.mixed.high r5.y, r30.x, r5.y, r4.z
603[200cc002_00000079] mov.u32u32 r0.z, r30.y
604[66968078_40776078] dp2acc.mixed.high r30.x, r30.x, r11.y, r29.w
605[66b4802c_002c6075] dp2acc.mixed.low r11.x, r29.y, r26.y, r11.x
606[66b68044_40446075] dp2acc.mixed.high r17.x, r29.y, r27.y, r17.x
607[66b88074_00746075] dp2acc.mixed.low r29.x, r29.y, r28.y, r29.x
608[66b28065_40116002] dp2acc.mixed.high r25.y, r0.z, r25.y, r4.y
609[66b88078_00786079] dp2acc.mixed.low r30.x, r30.y, r28.y, r30.x
610[66b6806d_40186079] dp2acc.mixed.high r27.y, r30.y, r27.y, r6.x
611[c0060017_04c4c037] ldg.a.u32 r5.w, g[r4.w+(r6.w<<2)], 4
612[c0060026_04c4c039] ldg.a.u32 r9.z, g[r4.w+(r7.x<<2)], 4
613[c0060046_04c4c03b] ldg.a.u32 r17.z, g[r4.w+(r7.y<<2)], 4
614[c0060059_04c3c063] ldg.a.u32 r22.y, g[r3.w+(r12.y<<2)], 4
615[200cc002_00000079] mov.u32u32 r0.z, r30.y
616[66b4802c_402c6075] dp2acc.mixed.high r11.x, r29.y, r26.y, r11.x
617[66b88075_40746075] dp2acc.mixed.high r29.y, r29.y, r28.y, r29.x
618[4390004a_1020007a] and.b r18.z, r30.z, c8.x
619[66b48015_00156002] dp2acc.mixed.low r5.y, r0.z, r26.y, r5.y
620[200cc002_00000079] mov.u32u32 r0.z, r30.y
621[66b88079_40786079] dp2acc.mixed.high r30.y, r30.y, r28.y, r30.x
622[c006006e_04c3c09b] ldg.a.u32 r27.z, g[r3.w+(r19.y<<2)], 4
623[643d045d_00163002] shrm r23.y, 2, r30.z, r5.z
624[643d0462_00163004] shrm r24.z, 4, r30.z, r5.z
625[66b48069_40156002] dp2acc.mixed.high r26.y, r0.z, r26.y, r5.y
626[643d047a_00163006] shrm r30.z, 6, r30.z, r5.z
627[4390094b_1020007b] (rpt1)and.b r18.w, (r)r30.w, c8.x
628[643e0440_00163002] shrm r16.x, 2, r31.x, r5.z
629[643e0442_00163004] shrm r16.z, 4, r31.x, r5.z
630[643e047c_00163006] shrm r31.x, 6, r31.x, r5.z
631[53900063_10200017] (sy)and.b r24.w, r5.w, c8.x
632[640b8467_00163002] shrm r25.w, 2, r5.w, r5.z
633[200cc002_0000006f] mov.u32u32 r0.z, r27.w
634[66a50001_00016059] dp2acc.mixed.low r0.y, r22.y, r18.z, r0.y
635[66b1802c_002c6059] dp2acc.mixed.low r11.x, r22.y, r24.w, r11.x
636[66b18069_0069606e] dp2acc.mixed.low r26.y, r27.z, r24.w, r26.y
637[66a50065_0065606e] dp2acc.mixed.low r25.y, r27.z, r18.z, r25.y
638[66a50001_40016059] dp2acc.mixed.high r0.y, r22.y, r18.z, r0.y
639[66b1802c_402c6059] dp2acc.mixed.high r11.x, r22.y, r24.w, r11.x
640[66b18063_4069606e] dp2acc.mixed.high r24.w, r27.z, r24.w, r26.y
641[66a5004a_4065606e] dp2acc.mixed.high r18.z, r27.z, r18.z, r25.y
642[66ae8001_0001605a] dp2acc.mixed.low r0.y, r22.z, r23.y, r0.y
643[66b3802c_002c605a] dp2acc.mixed.low r11.x, r22.z, r25.w, r11.x
644[66b38063_00636002] dp2acc.mixed.low r24.w, r0.z, r25.w, r24.w
645[200cc002_0000006f] mov.u32u32 r0.z, r27.w
646[66ae804a_004a606f] dp2acc.mixed.low r18.z, r27.w, r23.y, r18.z
647[66b3802c_402c605a] dp2acc.mixed.high r11.x, r22.z, r25.w, r11.x
648[43900069_10200026] and.b r26.y, r9.z, c8.x
649[66b38067_40636002] dp2acc.mixed.high r25.w, r0.z, r25.w, r24.w
650[c0060063_04c3c065] ldg.a.u32 r24.w, g[r3.w+(r12.z<<2)], 4
651[66ae8001_4001605a] dp2acc.mixed.high r0.y, r22.z, r23.y, r0.y
652[66ae805d_404a606f] dp2acc.mixed.high r23.y, r27.w, r23.y, r18.z
653[4390004a_10200046] and.b r18.z, r17.z, c8.x
654[66b48044_00446059] dp2acc.mixed.low r17.x, r22.y, r26.y, r17.x
655[66b4806d_006d606e] dp2acc.mixed.low r27.y, r27.z, r26.y, r27.y
656[66b10001_0001605b] dp2acc.mixed.low r0.y, r22.w, r24.z, r0.y
657[66b1005d_005d6070] dp2acc.mixed.low r23.y, r28.x, r24.z, r23.y
658[66a50079_0079606e] dp2acc.mixed.low r30.y, r27.z, r18.z, r30.y
659[200cc002_0000006f] mov.u32u32 r0.z, r27.w
660[66b48044_40446059] dp2acc.mixed.high r17.x, r22.y, r26.y, r17.x
661[66b10001_4001605b] dp2acc.mixed.high r0.y, r22.w, r24.z, r0.y
662[66b48069_406d606e] dp2acc.mixed.high r26.y, r27.z, r26.y, r27.y
663[66b10062_405d6070] dp2acc.mixed.high r24.z, r28.x, r24.z, r23.y
664[66a5006e_4079606e] dp2acc.mixed.high r27.z, r27.z, r18.z, r30.y
665[6413046d_00163002] shrm r27.y, 2, r9.z, r5.z
666[6423045d_00163002] shrm r23.y, 2, r17.z, r5.z
667[66bd0001_0001605c] dp2acc.mixed.low r0.y, r23.x, r30.z, r0.y
668[66bd0062_00626071] dp2acc.mixed.low r24.z, r28.y, r30.z, r24.z
669[66b68044_0044605a] dp2acc.mixed.low r17.x, r22.z, r27.y, r17.x
670[66b68069_00696002] dp2acc.mixed.low r26.y, r0.z, r27.y, r26.y
671[66ae806e_006e606f] dp2acc.mixed.low r27.z, r27.w, r23.y, r27.z
672[200cc002_0000006f] mov.u32u32 r0.z, r27.w
673[640b8468_00163004] shrm r26.x, 4, r5.w, r5.z
674[64130472_00163004] shrm r28.z, 4, r9.z, r5.z
675[66bd0001_4001605c] dp2acc.mixed.high r0.y, r23.x, r30.z, r0.y
676[66b68044_4044605a] dp2acc.mixed.high r17.x, r22.z, r27.y, r17.x
677[66ae806f_406e606f] dp2acc.mixed.high r27.w, r27.w, r23.y, r27.z
678[66bd007a_40626071] dp2acc.mixed.high r30.z, r28.y, r30.z, r24.z
679[66b6806d_40696002] dp2acc.mixed.high r27.y, r0.z, r27.y, r26.y
680[64230462_00163004] shrm r24.z, 4, r17.z, r5.z
681[66b4002c_002c605b] dp2acc.mixed.low r11.x, r22.w, r26.x, r11.x
682[66b40067_00676070] dp2acc.mixed.low r25.w, r28.x, r26.x, r25.w
683[66b90044_0044605b] dp2acc.mixed.low r17.x, r22.w, r28.z, r17.x
684[66b9006d_006d6070] dp2acc.mixed.low r27.y, r28.x, r28.z, r27.y
685[66b1006f_006f6070] dp2acc.mixed.low r27.w, r28.x, r24.z, r27.w
686[4390006c_1020001a] and.b r27.x, r6.z, c8.x
687[640d0469_00163002] shrm r26.y, 2, r6.z, r5.z
688[66b4002c_402c605b] dp2acc.mixed.high r11.x, r22.w, r26.x, r11.x
689[66b90044_4044605b] dp2acc.mixed.high r17.x, r22.w, r28.z, r17.x
690[66b40068_40676070] dp2acc.mixed.high r26.x, r28.x, r26.x, r25.w
691[66b90072_406d6070] dp2acc.mixed.high r28.z, r28.x, r28.z, r27.y
692[66b10070_406f6070] dp2acc.mixed.high r28.x, r28.x, r24.z, r27.w
693[640d046f_00163004] shrm r27.w, 4, r6.z, r5.z
694[640d041a_00163006] shrm r6.z, 6, r6.z, r5.z
695[200cc011_0000005c] mov.u32u32 r4.y, r23.x
696[640b8417_00163006] shrm r5.w, 6, r5.w, r5.z
697[64130426_00163006] shrm r9.z, 6, r9.z, r5.z
698[64230446_00163006] shrm r17.z, 6, r17.z, r5.z
699[4390006a_10200018] and.b r26.z, r6.x, c8.x
700[668b802c_002c605c] dp2acc.mixed.low r11.x, r23.x, r5.w, r11.x
701[668b8068_00686071] dp2acc.mixed.low r26.x, r28.y, r5.w, r26.x
702[66930044_00446011] dp2acc.mixed.low r17.x, r4.y, r9.z, r17.x
703[66930072_00726071] dp2acc.mixed.low r28.z, r28.y, r9.z, r28.z
704[66a30070_00706071] dp2acc.mixed.low r28.x, r28.y, r17.z, r28.x
705[200cc011_0000005c] mov.u32u32 r4.y, r23.x
706[43900073_10200027] and.b r28.w, r9.w, c8.x
707[43900030_10200047] and.b r12.x, r17.w, c8.x
708[66a50075_00756059] dp2acc.mixed.low r29.y, r22.y, r18.z, r29.y
709[668b802c_402c605c] dp2acc.mixed.high r11.x, r23.x, r5.w, r11.x
710[66930044_40446011] dp2acc.mixed.high r17.x, r4.y, r9.z, r17.x
711[668b8017_40686071] dp2acc.mixed.high r5.w, r28.y, r5.w, r26.x
712[66930026_40726071] dp2acc.mixed.high r9.z, r28.y, r9.z, r28.z
713[66a30071_40706071] dp2acc.mixed.high r28.y, r28.y, r17.z, r28.x
714[66a50059_40756059] dp2acc.mixed.high r22.y, r22.y, r18.z, r29.y
715[64138476_00163002] shrm r29.z, 2, r9.w, r5.z
716[6423843e_00163002] shrm r15.z, 2, r17.w, r5.z
717[643d8467_00163002] shrm r25.w, 2, r30.w, r5.z
718[640c046d_00163002] shrm r27.y, 2, r6.x, r5.z
719[66ae8059_0059605a] dp2acc.mixed.low r22.y, r22.z, r23.y, r22.y
720[64138477_00163004] shrm r29.w, 4, r9.w, r5.z
721[6423843f_00163004] shrm r15.w, 4, r17.w, r5.z
722[640c046e_00163004] shrm r27.z, 4, r6.x, r5.z
723[66ae805a_4059605a] dp2acc.mixed.high r22.z, r22.z, r23.y, r22.y
724[643d8468_00163004] shrm r26.x, 4, r30.w, r5.z
725[64138427_00163006] shrm r9.w, 6, r9.w, r5.z
726[64238447_00163006] shrm r17.w, 6, r17.w, r5.z
727[66b1005a_005a605b] dp2acc.mixed.low r22.z, r22.w, r24.z, r22.z
728[640c0418_00163006] shrm r6.x, 6, r6.x, r5.z
729[643d847b_00163006] shrm r30.w, 6, r30.w, r5.z
730[4390006b_10200019] and.b r26.w, r6.y, c8.x
731[66b1005b_405a605b] dp2acc.mixed.high r22.w, r22.w, r24.z, r22.z
732[640c8443_00163002] shrm r16.w, 2, r6.y, r5.z
733[43900031_10200048] and.b r12.y, r18.x, c8.x
734[43900074_10200028] and.b r29.x, r10.x, c8.x
735[66a3005b_005b605c] dp2acc.mixed.low r22.w, r23.x, r17.z, r22.w
736[6414044a_00163002] shrm r18.z, 2, r10.x, r5.z
737[6414044d_00163004] shrm r19.y, 4, r10.x, r5.z
738[64240459_00163002] shrm r22.y, 2, r18.x, r5.z
739[300cc002_00000063] (sy)mov.u32u32 r0.z, r24.w
740[66b5002c_002c6063] dp2acc.mixed.low r11.x, r24.w, r26.z, r11.x
741[66b98044_00446063] dp2acc.mixed.low r17.x, r24.w, r28.w, r17.x
742[200cc011_00000064] mov.u32u32 r4.y, r25.x
743[66a58001_00016002] dp2acc.mixed.low r0.y, r0.z, r18.w, r0.y
744[200cc002_00000063] mov.u32u32 r0.z, r24.w
745[66b5002c_402c6063] dp2acc.mixed.high r11.x, r24.w, r26.z, r11.x
746[66b98044_40446063] dp2acc.mixed.high r17.x, r24.w, r28.w, r17.x
747[66a3005c_405b605c] dp2acc.mixed.high r23.x, r23.x, r17.z, r22.w
748[66a58001_40016002] dp2acc.mixed.high r0.y, r0.z, r18.w, r0.y
749[200cc002_0000001a] mov.u32u32 r0.z, r6.z
750[c006001a_04c3c09d] ldg.a.u32 r6.z, g[r3.w+(r19.z<<2)], 4
751[66b6802c_002c6064] dp2acc.mixed.low r11.x, r25.x, r27.y, r11.x
752[66bb0044_00446011] dp2acc.mixed.low r17.x, r4.y, r29.z, r17.x
753[66b38001_00016064] dp2acc.mixed.low r0.y, r25.x, r25.w, r0.y
754[200cc011_00000064] mov.u32u32 r4.y, r25.x
755[66b6802c_402c6064] dp2acc.mixed.high r11.x, r25.x, r27.y, r11.x
756[640c8446_00163004] shrm r17.z, 4, r6.y, r5.z
757[66b38001_40016064] dp2acc.mixed.high r0.y, r25.x, r25.w, r0.y
758[66bb0044_40446011] dp2acc.mixed.high r17.x, r4.y, r29.z, r17.x
759[66b7002c_002c6065] dp2acc.mixed.low r11.x, r25.y, r27.z, r11.x
760[200cc011_00000066] mov.u32u32 r4.y, r25.z
761[66b40001_00016065] dp2acc.mixed.low r0.y, r25.y, r26.x, r0.y
762[66bb8044_00446065] dp2acc.mixed.low r17.x, r25.y, r29.w, r17.x
763[66b7002c_402c6065] dp2acc.mixed.high r11.x, r25.y, r27.z, r11.x
764[640c8419_00163006] shrm r6.y, 6, r6.y, r5.z
765[66b40001_40016065] dp2acc.mixed.high r0.y, r25.y, r26.x, r0.y
766[66bb8044_40446065] dp2acc.mixed.high r17.x, r25.y, r29.w, r17.x
767[668c002c_002c6011] dp2acc.mixed.low r11.x, r4.y, r6.x, r11.x
768[200cc011_00000066] mov.u32u32 r4.y, r25.z
769[66bd8001_00016066] dp2acc.mixed.low r0.y, r25.z, r30.w, r0.y
770[66938044_00446066] dp2acc.mixed.low r17.x, r25.z, r9.w, r17.x
771[6698005c_005c6063] dp2acc.mixed.low r23.x, r24.w, r12.x, r23.x
772[668c002c_402c6011] dp2acc.mixed.high r11.x, r4.y, r6.x, r11.x
773[66bd8001_40016066] dp2acc.mixed.high r0.y, r25.z, r30.w, r0.y
774[66938044_40446066] dp2acc.mixed.high r17.x, r25.z, r9.w, r17.x
775[66980063_405c6063] dp2acc.mixed.high r24.w, r24.w, r12.x, r23.x
776[64140428_00163006] shrm r10.x, 6, r10.x, r5.z
777[6424045a_00163004] shrm r22.z, 4, r18.x, r5.z
778[43900075_10200029] and.b r29.y, r10.y, c8.x
779[669f0063_00636064] dp2acc.mixed.low r24.w, r25.x, r15.z, r24.w
780[64148470_00163002] shrm r28.x, 2, r10.y, r5.z
781[4390005b_1020007d] and.b r22.w, r31.y, c8.x
782[64240448_00163006] shrm r18.x, 6, r18.x, r5.z
783[669f0064_40636064] dp2acc.mixed.high r25.x, r25.x, r15.z, r24.w
784[643e845d_00163002] shrm r23.y, 2, r31.y, r5.z
785[43900032_10200049] and.b r12.z, r18.y, c8.x
786[643e8462_00163004] shrm r24.z, 4, r31.y, r5.z
787[669f8064_00646065] dp2acc.mixed.low r25.x, r25.y, r15.w, r25.x
788[64148472_00163004] shrm r28.z, 4, r10.y, r5.z
789[643e847d_00163006] shrm r31.y, 6, r31.y, r5.z
790[64148429_00163006] shrm r10.y, 6, r10.y, r5.z
791[669f8065_40646065] dp2acc.mixed.high r25.y, r25.y, r15.w, r25.x
792[64248478_00163002] shrm r30.x, 2, r18.y, r5.z
793[64248479_00163004] shrm r30.y, 4, r18.y, r5.z
794[64248449_00163006] shrm r18.y, 6, r18.y, r5.z
795[66a38865_0065e066] (nop3) dp2acc.mixed.low r25.y, r25.z, r17.w, r25.y
796[66a38066_40656066] dp2acc.mixed.high r25.z, r25.z, r17.w, r25.y
797[76a5807a_007a601a] (sy)dp2acc.mixed.low r30.z, r6.z, r18.w, r30.z
798[66b50017_0017601a] dp2acc.mixed.low r5.w, r6.z, r26.z, r5.w
799[66b98026_0026601a] dp2acc.mixed.low r9.z, r6.z, r28.w, r9.z
800[66980071_0071601a] dp2acc.mixed.low r28.y, r6.z, r12.x, r28.y
801[200cc00e_0000001b] mov.u32u32 r3.z, r6.w
802[66a5804b_407a601a] dp2acc.mixed.high r18.w, r6.z, r18.w, r30.z
803[66b5006a_4017601a] dp2acc.mixed.high r26.z, r6.z, r26.z, r5.w
804[66b98073_4026601a] dp2acc.mixed.high r28.w, r6.z, r28.w, r9.z
805[6698001a_4071601a] dp2acc.mixed.high r6.z, r6.z, r12.x, r28.y
806[66b3804b_004b600e] dp2acc.mixed.low r18.w, r3.z, r25.w, r18.w
807[66b6806a_006a601b] dp2acc.mixed.low r26.z, r6.w, r27.y, r26.z
808[66bb0073_0073601b] dp2acc.mixed.low r28.w, r6.w, r29.z, r28.w
809[669f001a_001a601b] dp2acc.mixed.low r6.z, r6.w, r15.z, r6.z
810[200cc00e_0000001b] mov.u32u32 r3.z, r6.w
811[66b6806d_406a601b] dp2acc.mixed.high r27.y, r6.w, r27.y, r26.z
812[66bb0076_4073601b] dp2acc.mixed.high r29.z, r6.w, r29.z, r28.w
813[669f001b_401a601b] dp2acc.mixed.high r6.w, r6.w, r15.z, r6.z
814[66b38067_404b600e] dp2acc.mixed.high r25.w, r3.z, r25.w, r18.w
815[66b7006d_006d601c] dp2acc.mixed.low r27.y, r7.x, r27.z, r27.y
816[66bb8076_0076601c] dp2acc.mixed.low r29.z, r7.x, r29.w, r29.z
817[669f801b_001b601c] dp2acc.mixed.low r6.w, r7.x, r15.w, r6.w
818[66b40067_0067601c] dp2acc.mixed.low r25.w, r7.x, r26.x, r25.w
819[200cc00e_0000001d] mov.u32u32 r3.z, r7.y
820[66b7006e_406d601c] dp2acc.mixed.high r27.z, r7.x, r27.z, r27.y
821[66bb8077_4076601c] dp2acc.mixed.high r29.w, r7.x, r29.w, r29.z
822[66b40068_4067601c] dp2acc.mixed.high r26.x, r7.x, r26.x, r25.w
823[669f801c_401b601c] dp2acc.mixed.high r7.x, r7.x, r15.w, r6.w
824[668c006e_006e601d] dp2acc.mixed.low r27.z, r7.y, r6.x, r27.z
825[66938077_0077600e] dp2acc.mixed.low r29.w, r3.z, r9.w, r29.w
826[66bd8068_0068601d] dp2acc.mixed.low r26.x, r7.y, r30.w, r26.x
827[66a3801c_001c601d] dp2acc.mixed.low r7.x, r7.y, r17.w, r7.x
828[200cc00e_0000001d] mov.u32u32 r3.z, r7.y
829[668c0018_406e601d] dp2acc.mixed.high r6.x, r7.y, r6.x, r27.z
830[66bd807b_4068601d] dp2acc.mixed.high r30.w, r7.y, r30.w, r26.x
831[66a3801d_401c601d] dp2acc.mixed.high r7.y, r7.y, r17.w, r7.x
832[66938027_4077600e] dp2acc.mixed.high r9.w, r3.z, r9.w, r29.w
833[200cc00e_00000019] mov.u32u32 r3.z, r6.y
834[c0060019_04c3c067] ldg.a.u32 r6.y, g[r3.w+(r12.w<<2)], 4
835[76a60001_00016019] (sy)dp2acc.mixed.low r0.y, r6.y, r19.x, r0.y
836[66b5802c_002c6019] dp2acc.mixed.low r11.x, r6.y, r26.w, r11.x
837[66ba0044_00446019] dp2acc.mixed.low r17.x, r6.y, r29.x, r17.x
838[66988066_00666019] dp2acc.mixed.low r25.z, r6.y, r12.y, r25.z
839[66a60001_40016019] dp2acc.mixed.high r0.y, r6.y, r19.x, r0.y
840[66b5802c_402c6019] dp2acc.mixed.high r11.x, r6.y, r26.w, r11.x
841[66ba0044_40446019] dp2acc.mixed.high r17.x, r6.y, r29.x, r17.x
842[66988019_40666019] dp2acc.mixed.high r6.y, r6.y, r12.y, r25.z
843[c0060063_04c3c09f] ldg.a.u32 r24.w, g[r3.w+(r19.w<<2)], 4
844[200cc011_0000001a] mov.u32u32 r4.y, r6.z
845[66a1802c_002c601a] dp2acc.mixed.low r11.x, r6.z, r16.w, r11.x
846[66a00001_0001601a] dp2acc.mixed.low r0.y, r6.z, r16.x, r0.y
847[66ac8019_0019601a] dp2acc.mixed.low r6.y, r6.z, r22.y, r6.y
848[66a50044_00446011] dp2acc.mixed.low r17.x, r4.y, r18.z, r17.x
849[66a1802c_402c601a] dp2acc.mixed.high r11.x, r6.z, r16.w, r11.x
850[200cc011_0000001a] mov.u32u32 r4.y, r6.z
851[66a00001_4001601a] dp2acc.mixed.high r0.y, r6.z, r16.x, r0.y
852[66ac801a_4019601a] dp2acc.mixed.high r6.z, r6.z, r22.y, r6.y
853[66a3002c_002c601b] dp2acc.mixed.low r11.x, r6.w, r17.z, r11.x
854[66a50044_40446011] dp2acc.mixed.high r17.x, r4.y, r18.z, r17.x
855[200cc011_0000001c] mov.u32u32 r4.y, r7.x
856[66a10001_0001601b] dp2acc.mixed.low r0.y, r6.w, r16.z, r0.y
857[66a3002c_402c601b] dp2acc.mixed.high r11.x, r6.w, r17.z, r11.x
858[66a68044_0044601b] dp2acc.mixed.low r17.x, r6.w, r19.y, r17.x
859[66ad001a_001a601b] dp2acc.mixed.low r6.z, r6.w, r22.z, r6.z
860[66a10001_4001601b] dp2acc.mixed.high r0.y, r6.w, r16.z, r0.y
861[6687002c_002c6011] dp2acc.mixed.low r11.x, r4.y, r3.z, r11.x
862[66a68044_4044601b] dp2acc.mixed.high r17.x, r6.w, r19.y, r17.x
863[200cc011_0000001c] mov.u32u32 r4.y, r7.x
864[66ad001b_401a601b] dp2acc.mixed.high r6.w, r6.w, r22.z, r6.z
865[66be0801_0001601c] (nop1) dp2acc.mixed.low r0.y, r7.x, r31.x, r0.y
866[66940044_00446011] dp2acc.mixed.low r17.x, r4.y, r10.x, r17.x
867[200cc011_0000001c] mov.u32u32 r4.y, r7.x
868[66be0001_4001601c] dp2acc.mixed.high r0.y, r7.x, r31.x, r0.y
869[66a4081b_001b601c] (nop1) dp2acc.mixed.low r6.w, r7.x, r18.x, r6.w
870[6687002c_402c6011] dp2acc.mixed.high r11.x, r4.y, r3.z, r11.x
871[200cc011_0000001c] mov.u32u32 r4.y, r7.x
872[66a4001c_401be01c] (nop2) dp2acc.mixed.high r7.x, r7.x, r18.x, r6.w
873[66940044_40446011] dp2acc.mixed.high r17.x, r4.y, r10.x, r17.x
874[76a6007b_007b6063] (sy)dp2acc.mixed.low r30.w, r24.w, r19.x, r30.w
875[66b58018_00186063] dp2acc.mixed.low r6.x, r24.w, r26.w, r6.x
876[200cc011_00000064] mov.u32u32 r4.y, r25.x
877[66ba0027_00276063] dp2acc.mixed.low r9.w, r24.w, r29.x, r9.w
878[66a6004c_407b6063] dp2acc.mixed.high r19.x, r24.w, r19.x, r30.w
879[66b5806b_40186063] dp2acc.mixed.high r26.w, r24.w, r26.w, r6.x
880[c0060017_04c3c069] ldg.a.u32 r5.w, g[r3.w+(r13.x<<2)], 4
881[200cc012_00000063] mov.u32u32 r4.z, r24.w
882[66ba0074_40276063] dp2acc.mixed.high r29.x, r24.w, r29.x, r9.w
883[66a0004c_004c6011] dp2acc.mixed.low r19.x, r4.y, r16.x, r19.x
884[200cc011_00000064] mov.u32u32 r4.y, r25.x
885[66a1806b_006b6064] dp2acc.mixed.low r26.w, r25.x, r16.w, r26.w
886[6698801d_001d6012] dp2acc.mixed.low r7.y, r4.z, r12.y, r7.y
887[200cc012_00000063] mov.u32u32 r4.z, r24.w
888[66a00040_404c6011] dp2acc.mixed.high r16.x, r4.y, r16.x, r19.x
889[200cc011_00000064] mov.u32u32 r4.y, r25.x
890[66a18043_406b6064] dp2acc.mixed.high r16.w, r25.x, r16.w, r26.w
891[66988063_401d6012] dp2acc.mixed.high r24.w, r4.z, r12.y, r7.y
892[66a10040_00406065] dp2acc.mixed.low r16.x, r25.y, r16.z, r16.x
893[66a50074_00746011] dp2acc.mixed.low r29.x, r4.y, r18.z, r29.x
894[200cc011_00000064] mov.u32u32 r4.y, r25.x
895[66a30043_00436065] dp2acc.mixed.low r16.w, r25.y, r17.z, r16.w
896[66a10042_40406065] dp2acc.mixed.high r16.z, r25.y, r16.z, r16.x
897[66ac8063_00636064] dp2acc.mixed.low r24.w, r25.x, r22.y, r24.w
898[66a5004a_40746011] dp2acc.mixed.high r18.z, r4.y, r18.z, r29.x
899[200cc011_00000066] mov.u32u32 r4.y, r25.z
900[66a30046_40436065] dp2acc.mixed.high r17.z, r25.y, r17.z, r16.w
901[66ac8064_40636064] dp2acc.mixed.high r25.x, r25.x, r22.y, r24.w
902[66a6804a_004a6065] dp2acc.mixed.low r18.z, r25.y, r19.y, r18.z
903[66be0042_00426011] dp2acc.mixed.low r16.z, r4.y, r31.x, r16.z
904[200cc011_00000066] mov.u32u32 r4.y, r25.z
905[66ad0064_00646065] dp2acc.mixed.low r25.x, r25.y, r22.z, r25.x
906[66a6884d_404a6065] (nop1) dp2acc.mixed.high r19.y, r25.y, r19.y, r18.z
907[66be007c_40426011] dp2acc.mixed.high r31.x, r4.y, r31.x, r16.z
908[200cc011_00000066] mov.u32u32 r4.y, r25.z
909[6694004d_004d6066] dp2acc.mixed.low r19.y, r25.z, r10.x, r19.y
910[66ad0865_40646065] (nop1) dp2acc.mixed.high r25.y, r25.y, r22.z, r25.x
911[66870046_00466011] dp2acc.mixed.low r17.z, r4.y, r3.z, r17.z
912[66940028_404d6066] dp2acc.mixed.high r10.x, r25.z, r10.x, r19.y
913[c006004a_04c3c0a1] ldg.a.u32 r18.z, g[r3.w+(r20.x<<2)], 4
914[200cc011_00000066] mov.u32u32 r4.y, r25.z
915[66a40065_0065e066] (nop2) dp2acc.mixed.low r25.y, r25.z, r18.x, r25.y
916[6687000e_40466011] dp2acc.mixed.high r3.z, r4.y, r3.z, r17.z
917[66a40066_40656066] dp2acc.mixed.high r25.z, r25.z, r18.x, r25.y
918[76b6002c_002c6017] (sy)dp2acc.mixed.low r11.x, r5.w, r27.x, r11.x
919[66ba8044_00446017] dp2acc.mixed.low r17.x, r5.w, r29.y, r17.x
920[200cc011_00000018] mov.u32u32 r4.y, r6.x
921[200cc012_00000017] mov.u32u32 r4.z, r5.w
922[66b6002c_402c6017] dp2acc.mixed.high r11.x, r5.w, r27.x, r11.x
923[66ba8044_40446017] dp2acc.mixed.high r17.x, r5.w, r29.y, r17.x
924[66ad807c_007c604a] dp2acc.mixed.low r31.x, r18.z, r22.w, r31.x
925[66ad8001_00016012] dp2acc.mixed.low r0.y, r4.z, r22.w, r0.y
926[66b4802c_002c6018] dp2acc.mixed.low r11.x, r6.x, r26.y, r11.x
927[66b80044_00446011] dp2acc.mixed.low r17.x, r4.y, r28.x, r17.x
928[200cc011_00000018] mov.u32u32 r4.y, r6.x
929[200cc012_00000017] mov.u32u32 r4.z, r5.w
930[66b4802c_402c6018] dp2acc.mixed.high r11.x, r6.x, r26.y, r11.x
931[66ba8028_0028604a] dp2acc.mixed.low r10.x, r18.z, r29.y, r10.x
932[66b80044_40446011] dp2acc.mixed.high r17.x, r4.y, r28.x, r17.x
933[200cc011_0000001a] mov.u32u32 r4.y, r6.z
934[66b7802c_002c6019] dp2acc.mixed.low r11.x, r6.y, r27.w, r11.x
935[66ad8001_40016012] dp2acc.mixed.high r0.y, r4.z, r22.w, r0.y
936[66ad805b_407c604a] dp2acc.mixed.high r22.w, r18.z, r22.w, r31.x
937[66ba8075_4028604a] dp2acc.mixed.high r29.y, r18.z, r29.y, r10.x
938[66b7802c_402c6019] dp2acc.mixed.high r11.x, r6.y, r27.w, r11.x
939[66ae8001_00016018] dp2acc.mixed.low r0.y, r6.x, r23.y, r0.y
940[66b90044_00446019] dp2acc.mixed.low r17.x, r6.y, r28.z, r17.x
941[66b80075_0075604b] dp2acc.mixed.low r29.y, r18.w, r28.x, r29.y
942[6681002c_002c6011] dp2acc.mixed.low r11.x, r4.y, r0.z, r11.x
943[200cc011_0000001a] mov.u32u32 r4.y, r6.z
944[66ae8001_40016018] dp2acc.mixed.high r0.y, r6.x, r23.y, r0.y
945[66b80070_4075604b] dp2acc.mixed.high r28.x, r18.w, r28.x, r29.y
946[66b90044_40446019] dp2acc.mixed.high r17.x, r6.y, r28.z, r17.x
947[6681002c_402c6011] dp2acc.mixed.high r11.x, r4.y, r0.z, r11.x
948[200cc011_0000004a] mov.u32u32 r4.y, r18.z
949[66b10001_00016019] dp2acc.mixed.low r0.y, r6.y, r24.z, r0.y
950[66948044_0044601a] dp2acc.mixed.low r17.x, r6.z, r10.y, r17.x
951[6699001c_001c6017] dp2acc.mixed.low r7.x, r5.w, r12.z, r7.x
952[66b6000e_000e6011] dp2acc.mixed.low r3.z, r4.y, r27.x, r3.z
953[200cc011_0000004a] mov.u32u32 r4.y, r18.z
954[66b10001_40016019] dp2acc.mixed.high r0.y, r6.y, r24.z, r0.y
955[66948044_4044601a] dp2acc.mixed.high r17.x, r6.z, r10.y, r17.x
956[66990017_401c6017] dp2acc.mixed.high r5.w, r5.w, r12.z, r7.x
957[66b6006c_400e6011] dp2acc.mixed.high r27.x, r4.y, r27.x, r3.z
958[200cc00e_0000004b] mov.u32u32 r3.z, r18.w
959[200cc011_0000004a] mov.u32u32 r4.y, r18.z
960[66be8001_0001601a] dp2acc.mixed.low r0.y, r6.z, r31.y, r0.y
961[66b4806c_006c604b] dp2acc.mixed.low r27.x, r18.w, r26.y, r27.x
962[66ae805b_005b600e] dp2acc.mixed.low r22.w, r3.z, r23.y, r22.w
963[200cc00e_0000004b] mov.u32u32 r3.z, r18.w
964[66990066_00666011] dp2acc.mixed.low r25.z, r4.y, r12.z, r25.z
965[66b48069_406c604b] dp2acc.mixed.high r26.y, r18.w, r26.y, r27.x
966[200cc011_0000004a] mov.u32u32 r4.y, r18.z
967[66ae805d_405b600e] dp2acc.mixed.high r23.y, r3.z, r23.y, r22.w
968[c0060059_04c4c03d] ldg.a.u32 r22.y, g[r4.w+(r7.z<<2)], 4
969[66be8001_4001601a] dp2acc.mixed.high r0.y, r6.z, r31.y, r0.y
970[66b78069_0069604c] dp2acc.mixed.low r26.y, r19.x, r27.w, r26.y
971[6699004a_40666011] dp2acc.mixed.high r18.z, r4.y, r12.z, r25.z
972[66b1005d_005d604c] dp2acc.mixed.low r23.y, r19.x, r24.z, r23.y
973[200cc011_0000004c] mov.u32u32 r4.y, r19.x
974[66b7806f_4069604c] dp2acc.mixed.high r27.w, r19.x, r27.w, r26.y
975[66bc0017_00176018] dp2acc.mixed.low r5.w, r6.x, r30.x, r5.w
976[66b10062_405d604c] dp2acc.mixed.high r24.z, r19.x, r24.z, r23.y
977[66b90070_00706011] dp2acc.mixed.low r28.x, r4.y, r28.z, r28.x
978[200cc011_0000004c] mov.u32u32 r4.y, r19.x
979[6681006f_006f604d] dp2acc.mixed.low r27.w, r19.y, r0.z, r27.w
980[66be8062_0062604d] dp2acc.mixed.low r24.z, r19.y, r31.y, r24.z
981[66bc0018_40176018] dp2acc.mixed.high r6.x, r6.x, r30.x, r5.w
982[66b90072_40706011] dp2acc.mixed.high r28.z, r4.y, r28.z, r28.x
983[66810002_406f604d] dp2acc.mixed.high r0.z, r19.y, r0.z, r27.w
984[66be807d_4062604d] dp2acc.mixed.high r31.y, r19.y, r31.y, r24.z
985[c0060062_04c4c03f] ldg.a.u32 r24.z, g[r4.w+(r7.w<<2)], 4
986[c0060066_04c4c041] ldg.a.u32 r25.z, g[r4.w+(r8.x<<2)], 4
987[c006006a_04c4c043] ldg.a.u32 r26.z, g[r4.w+(r8.y<<2)], 4
988[c006006e_04c3c06b] ldg.a.u32 r27.z, g[r3.w+(r13.y<<2)], 4
989[66bc8018_00186019] dp2acc.mixed.low r6.x, r6.y, r30.y, r6.x
990[66948072_0072604d] dp2acc.mixed.low r28.z, r19.y, r10.y, r28.z
991[66bc084a_004a604b] (nop1) dp2acc.mixed.low r18.z, r18.w, r30.x, r18.z
992[66bc8019_40186019] dp2acc.mixed.high r6.y, r6.y, r30.y, r6.x
993[66948029_4072604d] dp2acc.mixed.high r10.y, r19.y, r10.y, r28.z
994[c0060072_04c3c0a3] ldg.a.u32 r28.z, g[r3.w+(r20.y<<2)], 4
995[c006002f_04c3c06d] ldg.a.u32 r11.w, g[r3.w+(r13.z<<2)], 4
996[66bc084b_404a604b] (nop1) dp2acc.mixed.high r18.w, r18.w, r30.x, r18.z
997[66a48819_0019601a] (nop1) dp2acc.mixed.low r6.y, r6.z, r18.y, r6.y
998[66bc884b_004b604c] (nop1) dp2acc.mixed.low r18.w, r19.x, r30.y, r18.w
999[66a4881a_4019601a] (nop1) dp2acc.mixed.high r6.z, r6.z, r18.y, r6.y
1000[66bc884c_404be04c] (nop3) dp2acc.mixed.high r19.x, r19.x, r30.y, r18.w
1001[66a4884c_004ce04d] (nop3) dp2acc.mixed.low r19.x, r19.y, r18.y, r19.x
1002[66a4804d_404c604d] dp2acc.mixed.high r19.y, r19.y, r18.y, r19.x
1003[53900076_10200059] (sy)and.b r29.z, r22.y, c8.x
1004[642c847a_00163002] shrm r30.z, 2, r22.y, r5.z
1005[642c847b_00163004] shrm r30.w, 4, r22.y, r5.z
1006[4390007c_10200062] and.b r31.x, r24.z, c8.x
1007[66bb0001_0001606e] dp2acc.mixed.low r0.y, r27.z, r29.z, r0.y
1008[66bb007d_007d6072] dp2acc.mixed.low r31.y, r28.z, r29.z, r31.y
1009[200cc011_0000006e] mov.u32u32 r4.y, r27.z
1010[200cc00e_00000071] mov.u32u32 r3.z, r28.y
1011[66bb0001_4001606e] dp2acc.mixed.high r0.y, r27.z, r29.z, r0.y
1012[66bb0076_407d6072] dp2acc.mixed.high r29.z, r28.z, r29.z, r31.y
1013[66be002c_002c6011] dp2acc.mixed.low r11.x, r4.y, r31.x, r11.x
1014[200cc011_00000072] mov.u32u32 r4.y, r28.z
1015[66bd0001_0001606f] dp2acc.mixed.low r0.y, r27.w, r30.z, r0.y
1016[66bd0076_00766073] dp2acc.mixed.low r29.z, r28.w, r30.z, r29.z
1017[642c8459_00163006] shrm r22.y, 6, r22.y, r5.z
1018[66be0002_00026011] dp2acc.mixed.low r0.z, r4.y, r31.x, r0.z
1019[66bd0001_4001606f] dp2acc.mixed.high r0.y, r27.w, r30.z, r0.y
1020[66bd007a_40766073] dp2acc.mixed.high r30.z, r28.w, r30.z, r29.z
1021[200cc011_0000006e] mov.u32u32 r4.y, r27.z
1022[4390001b_10200066] and.b r6.w, r25.z, c8.x
1023[66bd8001_00016070] dp2acc.mixed.low r0.y, r28.x, r30.w, r0.y
1024[66bd807a_007a6074] dp2acc.mixed.low r30.z, r29.x, r30.w, r30.z
1025[66be002c_402c6011] dp2acc.mixed.high r11.x, r4.y, r31.x, r11.x
1026[200cc011_00000072] mov.u32u32 r4.y, r28.z
1027[66bd8001_40016070] dp2acc.mixed.high r0.y, r28.x, r30.w, r0.y
1028[66bd807b_407a6074] dp2acc.mixed.high r30.w, r29.x, r30.w, r30.z
1029[668d8044_0044606e] dp2acc.mixed.low r17.x, r27.z, r6.w, r17.x
1030[66be007c_40026011] dp2acc.mixed.high r31.x, r4.y, r31.x, r0.z
1031[66ac8001_0001600e] dp2acc.mixed.low r0.y, r3.z, r22.y, r0.y
1032[200cc00e_00000075] mov.u32u32 r3.z, r29.y
1033[64310402_00163002] shrm r0.z, 2, r24.z, r5.z
1034[200cc011_00000070] mov.u32u32 r4.y, r28.x
1035[6433041f_00163002] shrm r7.w, 2, r25.z, r5.z
1036[66ac807b_007b600e] dp2acc.mixed.low r30.w, r3.z, r22.y, r30.w
1037[200cc00e_00000071] mov.u32u32 r3.z, r28.y
1038[6681002c_002c606f] dp2acc.mixed.low r11.x, r27.w, r0.z, r11.x
1039[6681007c_007c6073] dp2acc.mixed.low r31.x, r28.w, r0.z, r31.x
1040[668d8044_4044606e] dp2acc.mixed.high r17.x, r27.z, r6.w, r17.x
1041[66ac8001_4001600e] dp2acc.mixed.high r0.y, r3.z, r22.y, r0.y
1042[200cc00e_00000075] mov.u32u32 r3.z, r29.y
1043[6681002c_402c606f] dp2acc.mixed.high r11.x, r27.w, r0.z, r11.x
1044[66810002_407c6073] dp2acc.mixed.high r0.z, r28.w, r0.z, r31.x
1045[668f8044_0044606f] dp2acc.mixed.low r17.x, r27.w, r7.w, r17.x
1046[66ac8059_407b600e] dp2acc.mixed.high r22.y, r3.z, r22.y, r30.w
1047[6431040e_00163004] shrm r3.z, 4, r24.z, r5.z
1048[64330420_00163004] shrm r8.x, 4, r25.z, r5.z
1049[668f8044_4044606f] dp2acc.mixed.high r17.x, r27.w, r7.w, r17.x
1050[43900026_1020006a] and.b r9.z, r26.z, c8.x
1051[6687002c_002c6011] dp2acc.mixed.low r11.x, r4.y, r3.z, r11.x
1052[200cc011_00000074] mov.u32u32 r4.y, r29.x
1053[6435042a_00163002] shrm r10.z, 2, r26.z, r5.z
1054[6435042b_00163004] shrm r10.w, 4, r26.z, r5.z
1055[668d8029_00296072] dp2acc.mixed.low r10.y, r28.z, r6.w, r10.y
1056[66870002_00026011] dp2acc.mixed.low r0.z, r4.y, r3.z, r0.z
1057[200cc011_00000070] mov.u32u32 r4.y, r28.x
1058[64310462_00163006] shrm r24.z, 6, r24.z, r5.z
1059[668d801b_40296072] dp2acc.mixed.high r6.w, r28.z, r6.w, r10.y
1060[64330466_00163006] shrm r25.z, 6, r25.z, r5.z
1061[6687002c_402c6011] dp2acc.mixed.high r11.x, r4.y, r3.z, r11.x
1062[200cc011_00000074] mov.u32u32 r4.y, r29.x
1063[6435046a_00163006] shrm r26.z, 6, r26.z, r5.z
1064[43900077_1020005a] and.b r29.w, r22.z, c8.x
1065[66b1002c_002c6071] dp2acc.mixed.low r11.x, r28.y, r24.z, r11.x
1066[6687000e_40026011] dp2acc.mixed.high r3.z, r4.y, r3.z, r0.z
1067[200cc011_00000070] mov.u32u32 r4.y, r28.x
1068[200cc002_00000073] mov.u32u32 r0.z, r28.w
1069[43900027_1020006b] and.b r9.w, r26.w, c8.x
1070[6693004d_004d6072] dp2acc.mixed.low r19.y, r28.z, r9.z, r19.y
1071[66900044_00446011] dp2acc.mixed.low r17.x, r4.y, r8.x, r17.x
1072[200cc011_00000070] mov.u32u32 r4.y, r28.x
1073[668f801b_001b6002] dp2acc.mixed.low r6.w, r0.z, r7.w, r6.w
1074[200cc002_00000073] mov.u32u32 r0.z, r28.w
1075[66b1002c_402c6071] dp2acc.mixed.high r11.x, r28.y, r24.z, r11.x
1076[66900044_40446011] dp2acc.mixed.high r17.x, r4.y, r8.x, r17.x
1077[200cc011_0000006e] mov.u32u32 r4.y, r27.z
1078[668f801f_401b6002] dp2acc.mixed.high r7.w, r0.z, r7.w, r6.w
1079[200cc002_0000002f] mov.u32u32 r0.z, r11.w
1080[66b30044_00446071] dp2acc.mixed.low r17.x, r28.y, r25.z, r17.x
1081[6693001a_001a6011] dp2acc.mixed.low r6.z, r4.y, r9.z, r6.z
1082[200cc011_0000006e] mov.u32u32 r4.y, r27.z
1083[66bb8001_00016002] dp2acc.mixed.low r0.y, r0.z, r29.w, r0.y
1084[66b30044_40446071] dp2acc.mixed.high r17.x, r28.y, r25.z, r17.x
1085[200cc002_0000002f] mov.u32u32 r0.z, r11.w
1086[6693006e_401a6011] dp2acc.mixed.high r27.z, r4.y, r9.z, r6.z
1087[4390001c_10200067] and.b r7.x, r25.w, c8.x
1088[4390007d_10200063] and.b r31.y, r24.w, c8.x
1089[66930072_404d6072] dp2acc.mixed.high r28.z, r28.z, r9.z, r19.y
1090[6695006e_006e606f] dp2acc.mixed.low r27.z, r27.w, r10.z, r27.z
1091[668e0044_0044602f] dp2acc.mixed.low r17.x, r11.w, r7.x, r17.x
1092[66be802c_002c602f] dp2acc.mixed.low r11.x, r11.w, r31.y, r11.x
1093[66950072_00726073] dp2acc.mixed.low r28.z, r28.w, r10.z, r28.z
1094[6695006f_406e606f] dp2acc.mixed.high r27.w, r27.w, r10.z, r27.z
1095[668e0044_4044602f] dp2acc.mixed.high r17.x, r11.w, r7.x, r17.x
1096[66be802c_402c602f] dp2acc.mixed.high r11.x, r11.w, r31.y, r11.x
1097[66950073_40726073] dp2acc.mixed.high r28.w, r28.w, r10.z, r28.z
1098[6695806f_006f6070] dp2acc.mixed.low r27.w, r28.x, r10.w, r27.w
1099[6690001f_001f6074] dp2acc.mixed.low r7.w, r29.x, r8.x, r7.w
1100[66b1000e_000e6075] dp2acc.mixed.low r3.z, r29.y, r24.z, r3.z
1101[66958073_00736074] dp2acc.mixed.low r28.w, r29.x, r10.w, r28.w
1102[66958070_406f6070] dp2acc.mixed.high r28.x, r28.x, r10.w, r27.w
1103[66900020_401f6074] dp2acc.mixed.high r8.x, r29.x, r8.x, r7.w
1104[66b10062_400e6075] dp2acc.mixed.high r24.z, r29.y, r24.z, r3.z
1105[66958074_40736074] dp2acc.mixed.high r29.x, r29.x, r10.w, r28.w
1106[66b50070_00706071] dp2acc.mixed.low r28.x, r28.y, r26.z, r28.x
1107[66b30020_00206075] dp2acc.mixed.low r8.x, r29.y, r25.z, r8.x
1108[64318435_00163002] shrm r13.y, 2, r24.w, r5.z
1109[66b50074_00746075] dp2acc.mixed.low r29.x, r29.y, r26.z, r29.x
1110[66b50071_40706071] dp2acc.mixed.high r28.y, r28.y, r26.z, r28.x
1111[66b30066_40206075] dp2acc.mixed.high r25.z, r29.y, r25.z, r8.x
1112[669a802c_002c6030] dp2acc.mixed.low r11.x, r12.x, r13.y, r11.x
1113[66b50075_40746075] dp2acc.mixed.high r29.y, r29.y, r26.z, r29.x
1114[66938071_00716002] dp2acc.mixed.low r28.y, r0.z, r9.w, r28.y
1115[200cc002_0000002f] mov.u32u32 r0.z, r11.w
1116[642d0433_00163002] shrm r12.w, 2, r22.z, r5.z
1117[6433843e_00163002] shrm r15.z, 2, r25.w, r5.z
1118[64358440_00163002] shrm r16.x, 2, r26.w, r5.z
1119[66bb8001_40016002] dp2acc.mixed.high r0.y, r0.z, r29.w, r0.y
1120[200cc002_0000002f] mov.u32u32 r0.z, r11.w
1121[200cc011_00000030] mov.u32u32 r4.y, r12.x
1122[669a802c_402c6030] dp2acc.mixed.high r11.x, r12.x, r13.y, r11.x
1123[66998001_00016030] dp2acc.mixed.low r0.y, r12.x, r12.w, r0.y
1124[6693802f_40716002] dp2acc.mixed.high r11.w, r0.z, r9.w, r28.y
1125[c006006f_04c3c0a5] ldg.a.u32 r27.w, g[r3.w+(r20.z<<2)], 4
1126[669f0044_00446011] dp2acc.mixed.low r17.x, r4.y, r15.z, r17.x
1127[200cc011_00000030] mov.u32u32 r4.y, r12.x
1128[642d0434_00163004] shrm r13.x, 4, r22.z, r5.z
1129[66a0002f_002f6030] dp2acc.mixed.low r11.w, r12.x, r16.x, r11.w
1130[6433843f_00163004] shrm r15.w, 4, r25.w, r5.z
1131[64358442_00163004] shrm r16.z, 4, r26.w, r5.z
1132[64318436_00163004] shrm r13.z, 4, r24.w, r5.z
1133[66998001_40016030] dp2acc.mixed.high r0.y, r12.x, r12.w, r0.y
1134[669f0044_40446011] dp2acc.mixed.high r17.x, r4.y, r15.z, r17.x
1135[66a00030_402f6030] dp2acc.mixed.high r12.x, r12.x, r16.x, r11.w
1136[669b002c_002c6031] dp2acc.mixed.low r11.x, r12.y, r13.z, r11.x
1137[669a0001_00016031] dp2acc.mixed.low r0.y, r12.y, r13.x, r0.y
1138[669f8044_00446031] dp2acc.mixed.low r17.x, r12.y, r15.w, r17.x
1139[66a10030_00306031] dp2acc.mixed.low r12.x, r12.y, r16.z, r12.x
1140[642d045a_00163006] shrm r22.z, 6, r22.z, r5.z
1141[64338467_00163006] shrm r25.w, 6, r25.w, r5.z
1142[6435846b_00163006] shrm r26.w, 6, r26.w, r5.z
1143[64318463_00163006] shrm r24.w, 6, r24.w, r5.z
1144[669b002c_402c6031] dp2acc.mixed.high r11.x, r12.y, r13.z, r11.x
1145[669a0001_40016031] dp2acc.mixed.high r0.y, r12.y, r13.x, r0.y
1146[669f8044_40446031] dp2acc.mixed.high r17.x, r12.y, r15.w, r17.x
1147[66a10031_40306031] dp2acc.mixed.high r12.y, r12.y, r16.z, r12.x
1148[66b1802c_002c6032] dp2acc.mixed.low r11.x, r12.z, r24.w, r11.x
1149[66ad0001_00016032] dp2acc.mixed.low r0.y, r12.z, r22.z, r0.y
1150[66b38044_00446032] dp2acc.mixed.low r17.x, r12.z, r25.w, r17.x
1151[66b58031_00316032] dp2acc.mixed.low r12.y, r12.z, r26.w, r12.y
1152[4390007e_10200064] and.b r31.z, r25.x, c8.x
1153[4390001d_10200068] and.b r7.y, r26.x, c8.x
1154[43900028_1020006c] and.b r10.x, r27.x, c8.x
1155[43900078_1020005b] and.b r30.x, r22.w, c8.x
1156[66b1802c_402c6032] dp2acc.mixed.high r11.x, r12.z, r24.w, r11.x
1157[66ad0001_40016032] dp2acc.mixed.high r0.y, r12.z, r22.z, r0.y
1158[66b38044_40446032] dp2acc.mixed.high r17.x, r12.z, r25.w, r17.x
1159[66b58032_40316032] dp2acc.mixed.high r12.z, r12.z, r26.w, r12.y
1160[64320447_00163002] shrm r17.w, 2, r25.x, r5.z
1161[64340449_00163002] shrm r18.y, 2, r26.x, r5.z
1162[64320448_00163004] shrm r18.x, 4, r25.x, r5.z
1163[6434044a_00163004] shrm r18.z, 4, r26.x, r5.z
1164[64320464_00163006] shrm r25.x, 6, r25.x, r5.z
1165[64340468_00163006] shrm r26.x, 6, r26.x, r5.z
1166[642d8443_00163002] shrm r16.w, 2, r22.w, r5.z
1167[642d8446_00163004] shrm r17.z, 4, r22.w, r5.z
1168[6436044b_00163002] shrm r18.w, 2, r27.x, r5.z
1169[642d845b_00163006] shrm r22.w, 6, r22.w, r5.z
1170[43900079_1020005c] and.b r30.y, r23.x, c8.x
1171[6436044c_00163004] shrm r19.x, 4, r27.x, r5.z
1172[6436046c_00163006] shrm r27.x, 6, r27.x, r5.z
1173[4390007f_10200065] and.b r31.w, r25.y, c8.x
1174[4390001e_10200069] and.b r7.z, r26.y, c8.x
1175[43900029_1020006d] and.b r10.y, r27.y, c8.x
1176[6432844f_00163002] shrm r19.w, 2, r25.y, r5.z
1177[64348451_00163002] shrm r20.y, 2, r26.y, r5.z
1178[642e044d_00163002] shrm r19.y, 2, r23.x, r5.z
1179[6436846a_00163002] shrm r26.z, 2, r27.y, r5.z
1180[642e044e_00163004] shrm r19.z, 4, r23.x, r5.z
1181[64328450_00163004] shrm r20.x, 4, r25.y, r5.z
1182[6434845d_00163004] shrm r23.y, 4, r26.y, r5.z
1183[6436846e_00163004] shrm r27.z, 4, r27.y, r5.z
1184[642e045c_00163006] shrm r23.x, 6, r23.x, r5.z
1185[64328465_00163006] shrm r25.y, 6, r25.y, r5.z
1186[64348469_00163006] shrm r26.y, 6, r26.y, r5.z
1187[6436846d_00163006] shrm r27.y, 6, r27.y, r5.z
1188[300cc002_0000006f] (sy)mov.u32u32 r0.z, r27.w
1189[66be8062_0062606f] dp2acc.mixed.low r24.z, r27.w, r31.y, r24.z
1190[668e0066_0066606f] dp2acc.mixed.low r25.z, r27.w, r7.x, r25.z
1191[200cc011_00000070] mov.u32u32 r4.y, r28.x
1192[66bb8059_00596002] dp2acc.mixed.low r22.y, r0.z, r29.w, r22.y
1193[200cc002_0000006f] mov.u32u32 r0.z, r27.w
1194[66be807d_4062606f] dp2acc.mixed.high r31.y, r27.w, r31.y, r24.z
1195[668e081c_4066606f] (nop1) dp2acc.mixed.high r7.x, r27.w, r7.x, r25.z
1196[66bb8077_40596002] dp2acc.mixed.high r29.w, r0.z, r29.w, r22.y
1197[200cc002_0000006f] mov.u32u32 r0.z, r27.w
1198[669a807d_007d6070] dp2acc.mixed.low r31.y, r28.x, r13.y, r31.y
1199[669f001c_001c6011] dp2acc.mixed.low r7.x, r4.y, r15.z, r7.x
1200[66998077_00776070] dp2acc.mixed.low r29.w, r28.x, r12.w, r29.w
1201[66938075_00756002] dp2acc.mixed.low r29.y, r0.z, r9.w, r29.y
1202[200cc002_0000006f] mov.u32u32 r0.z, r27.w
1203[669a8035_407d6070] dp2acc.mixed.high r13.y, r28.x, r13.y, r31.y
1204[66998033_40776070] dp2acc.mixed.high r12.w, r28.x, r12.w, r29.w
1205[200cc011_00000070] mov.u32u32 r4.y, r28.x
1206[6693806f_40756002] dp2acc.mixed.high r27.w, r0.z, r9.w, r29.y
1207[c0060073_04c3c06f] ldg.a.u32 r28.w, g[r3.w+(r13.w<<2)], 4
1208[c006007a_04c3c0a7] ldg.a.u32 r30.z, g[r3.w+(r20.w<<2)], 4
1209[c0060017_04c3c071] ldg.a.u32 r5.w, g[r3.w+(r14.x<<2)], 4
1210[669b0035_00356071] dp2acc.mixed.low r13.y, r28.y, r13.z, r13.y
1211[669a0033_00336071] dp2acc.mixed.low r12.w, r28.y, r13.x, r12.w
1212[669f003e_401c6011] dp2acc.mixed.high r15.z, r4.y, r15.z, r7.x
1213[200cc011_00000072] mov.u32u32 r4.y, r28.z
1214[66a0006f_006f6070] dp2acc.mixed.low r27.w, r28.x, r16.x, r27.w
1215[669a0034_40336071] dp2acc.mixed.high r13.x, r28.y, r13.x, r12.w
1216[669f803e_003e6071] dp2acc.mixed.low r15.z, r28.y, r15.w, r15.z
1217[669b0036_40356071] dp2acc.mixed.high r13.z, r28.y, r13.z, r13.y
1218[66a00070_406f6070] dp2acc.mixed.high r28.x, r28.x, r16.x, r27.w
1219[66ad0034_00346011] dp2acc.mixed.low r13.x, r4.y, r22.z, r13.x
1220[200cc011_00000072] mov.u32u32 r4.y, r28.z
1221[669f803f_403e6071] dp2acc.mixed.high r15.w, r28.y, r15.w, r15.z
1222[66a10070_00706071] dp2acc.mixed.low r28.x, r28.y, r16.z, r28.x
1223[66b18036_00366072] dp2acc.mixed.low r13.z, r28.z, r24.w, r13.z
1224[66ad005a_40346011] dp2acc.mixed.high r22.z, r4.y, r22.z, r13.x
1225[66b3803f_003f6072] dp2acc.mixed.low r15.w, r28.z, r25.w, r15.w
1226[66a10071_40706071] dp2acc.mixed.high r28.y, r28.y, r16.z, r28.x
1227[66b18863_40366072] (nop1) dp2acc.mixed.high r24.w, r28.z, r24.w, r13.z
1228[66b38067_403f6072] dp2acc.mixed.high r25.w, r28.z, r25.w, r15.w
1229[66b58871_0071e072] (nop3) dp2acc.mixed.low r28.y, r28.z, r26.w, r28.y
1230[66b58072_40716072] dp2acc.mixed.high r28.z, r28.z, r26.w, r28.y
1231[76bc0001_00016073] (sy)dp2acc.mixed.low r0.y, r28.w, r30.x, r0.y
1232[66bf002c_002c6073] dp2acc.mixed.low r11.x, r28.w, r31.z, r11.x
1233[668e8044_00446073] dp2acc.mixed.low r17.x, r28.w, r7.y, r17.x
1234[66940032_00326073] dp2acc.mixed.low r12.z, r28.w, r10.x, r12.z
1235[66bc0001_40016073] dp2acc.mixed.high r0.y, r28.w, r30.x, r0.y
1236[66bf002c_402c6073] dp2acc.mixed.high r11.x, r28.w, r31.z, r11.x
1237[668e8044_40446073] dp2acc.mixed.high r17.x, r28.w, r7.y, r17.x
1238[66940073_40326073] dp2acc.mixed.high r28.w, r28.w, r10.x, r12.z
1239[c006002f_04c3c0a9] ldg.a.u32 r11.w, g[r3.w+(r21.x<<2)], 4
1240[c0060033_04c4c045] ldg.a.u32 r12.w, g[r4.w+(r8.z<<2)], 4
1241[200cc011_00000076] mov.u32u32 r4.y, r29.z
1242[66a3802c_002c6074] dp2acc.mixed.low r11.x, r29.x, r17.w, r11.x
1243[66a48044_00446074] dp2acc.mixed.low r17.x, r29.x, r18.y, r17.x
1244[66a18001_00016074] dp2acc.mixed.low r0.y, r29.x, r16.w, r0.y
1245[66bf0063_0063607a] dp2acc.mixed.low r24.w, r30.z, r31.z, r24.w
1246[66a3802c_402c6074] dp2acc.mixed.high r11.x, r29.x, r17.w, r11.x
1247[66a48044_40446074] dp2acc.mixed.high r17.x, r29.x, r18.y, r17.x
1248[66a18001_40016074] dp2acc.mixed.high r0.y, r29.x, r16.w, r0.y
1249[668e8067_0067607a] dp2acc.mixed.low r25.w, r30.z, r7.y, r25.w
1250[66a4002c_002c6075] dp2acc.mixed.low r11.x, r29.y, r18.x, r11.x
1251[66a50044_00446075] dp2acc.mixed.low r17.x, r29.y, r18.z, r17.x
1252[66a30001_00016075] dp2acc.mixed.low r0.y, r29.y, r17.z, r0.y
1253[200cc002_0000007b] mov.u32u32 r0.z, r30.w
1254[66a4002c_402c6075] dp2acc.mixed.high r11.x, r29.y, r18.x, r11.x
1255[66a50044_40446075] dp2acc.mixed.high r17.x, r29.y, r18.z, r17.x
1256[66bf007e_4063607a] dp2acc.mixed.high r31.z, r30.z, r31.z, r24.w
1257[668e801d_4067607a] dp2acc.mixed.high r7.y, r30.z, r7.y, r25.w
1258[66b2002c_002c6011] dp2acc.mixed.low r11.x, r4.y, r25.x, r11.x
1259[200cc011_00000076] mov.u32u32 r4.y, r29.z
1260[66a30001_40016075] dp2acc.mixed.high r0.y, r29.y, r17.z, r0.y
1261[66a58073_00736074] dp2acc.mixed.low r28.w, r29.x, r18.w, r28.w
1262[66a3807e_007e607b] dp2acc.mixed.low r31.z, r30.w, r17.w, r31.z
1263[66b40044_00446011] dp2acc.mixed.low r17.x, r4.y, r26.x, r17.x
1264[200cc011_00000076] mov.u32u32 r4.y, r29.z
1265[66a4801d_001d6002] dp2acc.mixed.low r7.y, r0.z, r18.y, r7.y
1266[66ad8001_00016076] dp2acc.mixed.low r0.y, r29.z, r22.w, r0.y
1267[200cc002_0000007b] mov.u32u32 r0.z, r30.w
1268[66b2002c_402c6011] dp2acc.mixed.high r11.x, r4.y, r25.x, r11.x
1269[200cc011_00000076] mov.u32u32 r4.y, r29.z
1270[66a58074_40736074] dp2acc.mixed.high r29.x, r29.x, r18.w, r28.w
1271[66a38047_407e607b] dp2acc.mixed.high r17.w, r30.w, r17.w, r31.z
1272[66ad8001_40016076] dp2acc.mixed.high r0.y, r29.z, r22.w, r0.y
1273[66b40044_40446011] dp2acc.mixed.high r17.x, r4.y, r26.x, r17.x
1274[200cc011_0000007a] mov.u32u32 r4.y, r30.z
1275[66a48049_401d6002] dp2acc.mixed.high r18.y, r0.z, r18.y, r7.y
1276[200cc002_00000017] mov.u32u32 r0.z, r5.w
1277[66a60074_00746075] dp2acc.mixed.low r29.x, r29.y, r19.x, r29.x
1278[66bc005a_005a6011] dp2acc.mixed.low r22.z, r4.y, r30.x, r22.z
1279[200cc011_0000007a] mov.u32u32 r4.y, r30.z
1280[66a40047_0047607c] dp2acc.mixed.low r17.w, r31.x, r18.x, r17.w
1281[66a50049_0049607c] dp2acc.mixed.low r18.y, r31.x, r18.z, r18.y
1282[66bc8001_00016002] dp2acc.mixed.low r0.y, r0.z, r30.y, r0.y
1283[66bc0078_405a6011] dp2acc.mixed.high r30.x, r4.y, r30.x, r22.z
1284[200cc011_0000007a] mov.u32u32 r4.y, r30.z
1285[200cc002_00000017] mov.u32u32 r0.z, r5.w
1286[66a60075_40746075] dp2acc.mixed.high r29.y, r29.y, r19.x, r29.x
1287[66a18078_0078607b] dp2acc.mixed.low r30.x, r30.w, r16.w, r30.x
1288[66940072_00726011] dp2acc.mixed.low r28.z, r4.y, r10.x, r28.z
1289[200cc011_0000007a] mov.u32u32 r4.y, r30.z
1290[66a40048_4047607c] dp2acc.mixed.high r18.x, r31.x, r18.x, r17.w
1291[66a18043_4078607b] dp2acc.mixed.high r16.w, r30.w, r16.w, r30.x
1292[66a5004a_4049607c] dp2acc.mixed.high r18.z, r31.x, r18.z, r18.y
1293[6694007a_40726011] dp2acc.mixed.high r30.z, r4.y, r10.x, r28.z
1294[66bc8001_40016002] dp2acc.mixed.high r0.y, r0.z, r30.y, r0.y
1295[66a30043_0043607c] dp2acc.mixed.low r16.w, r31.x, r17.z, r16.w
1296[66b60075_00756076] dp2acc.mixed.low r29.y, r29.z, r27.x, r29.y
1297[66a5807a_007a607b] dp2acc.mixed.low r30.z, r30.w, r18.w, r30.z
1298[66b20048_0048607d] dp2acc.mixed.low r18.x, r31.y, r25.x, r18.x
1299[66a30046_4043607c] dp2acc.mixed.high r17.z, r31.x, r17.z, r16.w
1300[66b4004a_004a607d] dp2acc.mixed.low r18.z, r31.y, r26.x, r18.z
1301[66a5807b_407a607b] dp2acc.mixed.high r30.w, r30.w, r18.w, r30.z
1302[66b60076_40756076] dp2acc.mixed.high r29.z, r29.z, r27.x, r29.y
1303[66ad8046_0046607d] dp2acc.mixed.low r17.z, r31.y, r22.w, r17.z
1304[66b20064_4048607d] dp2acc.mixed.high r25.x, r31.y, r25.x, r18.x
1305[66a6007b_007b607c] dp2acc.mixed.low r30.w, r31.x, r19.x, r30.w
1306[66b40068_404a607d] dp2acc.mixed.high r26.x, r31.y, r26.x, r18.z
1307[66ad805b_4046607d] dp2acc.mixed.high r22.w, r31.y, r22.w, r17.z
1308[c0060046_04c4c047] ldg.a.u32 r17.z, g[r4.w+(r8.w<<2)], 4
1309[66bf802c_002c6017] dp2acc.mixed.low r11.x, r5.w, r31.w, r11.x
1310[66a6007c_407b607c] dp2acc.mixed.high r31.x, r31.x, r19.x, r30.w
1311[668f0044_00446017] dp2acc.mixed.low r17.x, r5.w, r7.z, r17.x
1312[66948076_00766017] dp2acc.mixed.low r29.z, r5.w, r10.y, r29.z
1313[66bf802c_402c6017] dp2acc.mixed.high r11.x, r5.w, r31.w, r11.x
1314[66b6007c_007c607d] dp2acc.mixed.low r31.x, r31.y, r27.x, r31.x
1315[668f0044_40446017] dp2acc.mixed.high r17.x, r5.w, r7.z, r17.x
1316[66948017_40766017] dp2acc.mixed.high r5.w, r5.w, r10.y, r29.z
1317[66a68001_00016018] dp2acc.mixed.low r0.y, r6.x, r19.y, r0.y
1318[66b6007d_407c607d] dp2acc.mixed.high r31.y, r31.y, r27.x, r31.x
1319[66a7802c_002c6018] dp2acc.mixed.low r11.x, r6.x, r19.w, r11.x
1320[66a88044_00446018] dp2acc.mixed.low r17.x, r6.x, r20.y, r17.x
1321[66b50017_00176018] dp2acc.mixed.low r5.w, r6.x, r26.z, r5.w
1322[66a68001_40016018] dp2acc.mixed.high r0.y, r6.x, r19.y, r0.y
1323[66a7802c_402c6018] dp2acc.mixed.high r11.x, r6.x, r19.w, r11.x
1324[66a88044_40446018] dp2acc.mixed.high r17.x, r6.x, r20.y, r17.x
1325[66b50018_40176018] dp2acc.mixed.high r6.x, r6.x, r26.z, r5.w
1326[66a70001_00016019] dp2acc.mixed.low r0.y, r6.y, r19.z, r0.y
1327[66a8002c_002c6019] dp2acc.mixed.low r11.x, r6.y, r20.x, r11.x
1328[66ae8044_00446019] dp2acc.mixed.low r17.x, r6.y, r23.y, r17.x
1329[66b70018_00186019] dp2acc.mixed.low r6.x, r6.y, r27.z, r6.x
1330[66a70001_40016019] dp2acc.mixed.high r0.y, r6.y, r19.z, r0.y
1331[66a8002c_402c6019] dp2acc.mixed.high r11.x, r6.y, r20.x, r11.x
1332[66ae8044_40446019] dp2acc.mixed.high r17.x, r6.y, r23.y, r17.x
1333[66b70019_40186019] dp2acc.mixed.high r6.y, r6.y, r27.z, r6.x
1334[66ae0001_0001601a] dp2acc.mixed.low r0.y, r6.z, r23.x, r0.y
1335[66b2802c_002c601a] dp2acc.mixed.low r11.x, r6.z, r25.y, r11.x
1336[66b48044_0044601a] dp2acc.mixed.low r17.x, r6.z, r26.y, r17.x
1337[66b68019_0019601a] dp2acc.mixed.low r6.y, r6.z, r27.y, r6.y
1338[66ae0001_4001601a] dp2acc.mixed.high r0.y, r6.z, r23.x, r0.y
1339[66b2802c_402c601a] dp2acc.mixed.high r11.x, r6.z, r25.y, r11.x
1340[66b48044_4044601a] dp2acc.mixed.high r17.x, r6.z, r26.y, r17.x
1341[66b6801a_4019601a] dp2acc.mixed.high r6.z, r6.z, r27.y, r6.y
1342[300cc002_0000002f] (sy)mov.u32u32 r0.z, r11.w
1343[66bf8064_0064602f] dp2acc.mixed.low r25.x, r11.w, r31.w, r25.x
1344[668f0068_0068602f] dp2acc.mixed.low r26.x, r11.w, r7.z, r26.x
1345[200cc011_00000032] mov.u32u32 r4.y, r12.z
1346[66bc805b_005b6002] dp2acc.mixed.low r22.w, r0.z, r30.y, r22.w
1347[200cc002_0000002f] mov.u32u32 r0.z, r11.w
1348[66bf807f_4064602f] dp2acc.mixed.high r31.w, r11.w, r31.w, r25.x
1349[668f001e_4068602f] dp2acc.mixed.high r7.z, r11.w, r7.z, r26.x
1350[43900072_10200033] and.b r28.z, r12.w, c8.x
1351[66bc8079_405b6002] dp2acc.mixed.high r30.y, r0.z, r30.y, r22.w
1352[200cc002_0000002f] mov.u32u32 r0.z, r11.w
1353[66a7807f_007f6030] dp2acc.mixed.low r31.w, r12.x, r19.w, r31.w
1354[66a8801e_001e6030] dp2acc.mixed.low r7.z, r12.x, r20.y, r7.z
1355[66a68079_00796030] dp2acc.mixed.low r30.y, r12.x, r19.y, r30.y
1356[6694807d_007d6002] dp2acc.mixed.low r31.y, r0.z, r10.y, r31.y
1357[200cc002_0000002f] mov.u32u32 r0.z, r11.w
1358[66a7804f_407f6030] dp2acc.mixed.high r19.w, r12.x, r19.w, r31.w
1359[66a88051_401e6030] dp2acc.mixed.high r20.y, r12.x, r20.y, r7.z
1360[66a6804d_40796030] dp2acc.mixed.high r19.y, r12.x, r19.y, r30.y
1361[6694802f_407d6002] dp2acc.mixed.high r11.w, r0.z, r10.y, r31.y
1362[200cc002_00000031] mov.u32u32 r0.z, r12.y
1363[66a8004f_004f6031] dp2acc.mixed.low r19.w, r12.y, r20.x, r19.w
1364[66a7004d_004d6031] dp2acc.mixed.low r19.y, r12.y, r19.z, r19.y
1365[66b5002f_002f6030] dp2acc.mixed.low r11.w, r12.x, r26.z, r11.w
1366[66ae8051_00516002] dp2acc.mixed.low r20.y, r0.z, r23.y, r20.y
1367[200cc002_00000031] mov.u32u32 r0.z, r12.y
1368[66a80050_404f6031] dp2acc.mixed.high r20.x, r12.y, r20.x, r19.w
1369[66b50030_402f6030] dp2acc.mixed.high r12.x, r12.x, r26.z, r11.w
1370[66a7004e_404d6031] dp2acc.mixed.high r19.z, r12.y, r19.z, r19.y
1371[c006004a_04c4c049] ldg.a.u32 r18.z, g[r4.w+(r9.x<<2)], 4
1372[66ae805d_40516002] dp2acc.mixed.high r23.y, r0.z, r23.y, r20.y
1373[66b28050_00506032] dp2acc.mixed.low r20.x, r12.z, r25.y, r20.x
1374[66b70030_00306031] dp2acc.mixed.low r12.x, r12.y, r27.z, r12.x
1375[66ae004e_004e6011] dp2acc.mixed.low r19.z, r4.y, r23.x, r19.z
1376[66b4805d_005d6032] dp2acc.mixed.low r23.y, r12.z, r26.y, r23.y
1377[200cc011_00000032] mov.u32u32 r4.y, r12.z
1378[66b70031_40306031] dp2acc.mixed.high r12.y, r12.y, r27.z, r12.x
1379[66b28065_40506032] dp2acc.mixed.high r25.y, r12.z, r25.y, r20.x
1380[66b48069_405d6032] dp2acc.mixed.high r26.y, r12.z, r26.y, r23.y
1381[66ae005c_404e6011] dp2acc.mixed.high r23.x, r4.y, r23.x, r19.z
1382[c006004e_04c4c04b] ldg.a.u32 r19.z, g[r4.w+(r9.y<<2)], 4
1383[66b68031_00316032] dp2acc.mixed.low r12.y, r12.z, r27.y, r12.y
1384[43900078_10200046] and.b r30.x, r17.z, c8.x
1385[64198476_00163002] shrm r29.z, 2, r12.w, r5.z
1386[64198477_00163004] shrm r29.w, 4, r12.w, r5.z
1387[66b68032_40316032] dp2acc.mixed.high r12.z, r12.z, r27.y, r12.y
1388[c006006a_04c3c073] ldg.a.u32 r26.z, g[r3.w+(r14.y<<2)], 4
1389[c006006e_04c3c0ab] ldg.a.u32 r27.z, g[r3.w+(r21.y<<2)], 4
1390[00001000_00000000] (ss)nop
1391[c0060021_04c3c075] ldg.a.u32 r8.y, g[r3.w+(r14.z<<2)], 4
1392[6423047c_00163002] shrm r31.x, 2, r17.z, r5.z
1393[64198433_00163006] shrm r12.w, 6, r12.w, r5.z
1394[6423047d_00163004] shrm r31.y, 4, r17.z, r5.z
1395[64230446_00163006] shrm r17.z, 6, r17.z, r5.z
1396[43900079_10200047] and.b r30.y, r17.w, c8.x
1397[43900073_10200034] and.b r28.w, r13.x, c8.x
1398[641a0425_00163002] shrm r9.y, 2, r13.x, r5.z
1399[641a0426_00163004] shrm r9.z, 4, r13.x, r5.z
1400[64238427_00163002] shrm r9.w, 2, r17.w, r5.z
1401[641a0434_00163006] shrm r13.x, 6, r13.x, r5.z
1402[64238428_00163004] shrm r10.x, 4, r17.w, r5.z
1403[43900074_10200035] and.b r29.x, r13.y, c8.x
1404[64238447_00163006] shrm r17.w, 6, r17.w, r5.z
1405[641a842f_00163002] shrm r11.w, 2, r13.y, r5.z
1406[4390007a_10200048] and.b r30.z, r18.x, c8.x
1407[641a8430_00163004] shrm r12.x, 4, r13.y, r5.z
1408[64240431_00163002] shrm r12.y, 2, r18.x, r5.z
1409[641a8435_00163006] shrm r13.y, 6, r13.y, r5.z
1410[43900075_10200036] and.b r29.y, r13.z, c8.x
1411[641b043e_00163002] shrm r15.z, 2, r13.z, r5.z
1412[641b043f_00163004] shrm r15.w, 4, r13.z, r5.z
1413[641b0436_00163006] shrm r13.z, 6, r13.z, r5.z
1414[4390007b_10200049] and.b r30.w, r18.y, c8.x
1415[64248440_00163002] shrm r16.x, 2, r18.y, r5.z
1416[64248442_00163004] shrm r16.z, 4, r18.y, r5.z
1417[64248449_00163006] shrm r18.y, 6, r18.y, r5.z
1418[300cc011_0000006e] (sy)mov.u32u32 r4.y, r27.z
1419[66b90001_0001606a] dp2acc.mixed.low r0.y, r26.z, r28.z, r0.y
1420[4390001b_1020004e] and.b r6.w, r19.z, c8.x
1421[66bc0065_0065606e] dp2acc.mixed.low r25.y, r27.z, r30.x, r25.y
1422[66b9005c_005c6011] dp2acc.mixed.low r23.x, r4.y, r28.z, r23.x
1423[200cc011_0000006e] mov.u32u32 r4.y, r27.z
1424[66b90001_4001606a] dp2acc.mixed.high r0.y, r26.z, r28.z, r0.y
1425[668d801a_001a606a] dp2acc.mixed.low r6.z, r26.z, r6.w, r6.z
1426[64250415_00163002] shrm r5.y, 2, r18.z, r5.z
1427[66b90072_405c6011] dp2acc.mixed.high r28.z, r4.y, r28.z, r23.x
1428[c0060059_04c3c0ad] ldg.a.u32 r22.y, g[r3.w+(r21.z<<2)], 4
1429[200cc011_0000006a] mov.u32u32 r4.y, r26.z
1430[66bb0001_0001606b] dp2acc.mixed.low r0.y, r26.w, r29.z, r0.y
1431[6427041f_00163002] shrm r7.w, 2, r19.z, r5.z
1432[66bb0072_0072606f] dp2acc.mixed.low r28.z, r27.w, r29.z, r28.z
1433[66bc002c_002c6011] dp2acc.mixed.low r11.x, r4.y, r30.x, r11.x
1434[200cc011_0000006a] mov.u32u32 r4.y, r26.z
1435[66bb0001_4001606b] dp2acc.mixed.high r0.y, r26.w, r29.z, r0.y
1436[66bb0076_4072606f] dp2acc.mixed.high r29.z, r27.w, r29.z, r28.z
1437[200cc002_0000006d] mov.u32u32 r0.z, r27.y
1438[66bc002c_402c6011] dp2acc.mixed.high r11.x, r4.y, r30.x, r11.x
1439[43900011_1020004a] and.b r4.y, r18.z, c8.x
1440[66bb8001_0001606c] dp2acc.mixed.low r0.y, r27.x, r29.w, r0.y
1441[66bc0078_4065606e] dp2acc.mixed.high r30.x, r27.z, r30.x, r25.y
1442[c0060062_04c3c077] ldg.a.u32 r24.z, g[r3.w+(r14.w<<2)], 4
1443[66bb8076_00766070] dp2acc.mixed.low r29.z, r28.x, r29.w, r29.z
1444[66888044_0044606a] dp2acc.mixed.low r17.x, r26.z, r4.y, r17.x
1445[66be002c_002c606b] dp2acc.mixed.low r11.x, r26.w, r31.x, r11.x
1446[66bb8001_4001606c] dp2acc.mixed.high r0.y, r27.x, r29.w, r0.y
1447[64250417_00163004] shrm r5.w, 4, r18.z, r5.z
1448[66888044_4044606a] dp2acc.mixed.high r17.x, r26.z, r4.y, r17.x
1449[668d806a_401a606a] dp2acc.mixed.high r26.z, r26.z, r6.w, r6.z
1450[64270420_00163004] shrm r8.x, 4, r19.z, r5.z
1451[66be002c_402c606b] dp2acc.mixed.high r11.x, r26.w, r31.x, r11.x
1452[668a8044_0044606b] dp2acc.mixed.low r17.x, r26.w, r5.y, r17.x
1453[668f806a_006a606b] dp2acc.mixed.low r26.z, r26.w, r7.w, r26.z
1454[66998001_00016002] dp2acc.mixed.low r0.y, r0.z, r12.w, r0.y
1455[66bb8077_40766070] dp2acc.mixed.high r29.w, r28.x, r29.w, r29.z
1456[668a8044_4044606b] dp2acc.mixed.high r17.x, r26.w, r5.y, r17.x
1457[200cc002_00000071] mov.u32u32 r0.z, r28.y
1458[668f806b_406a606b] dp2acc.mixed.high r26.w, r26.w, r7.w, r26.z
1459[66be802c_002c606c] dp2acc.mixed.low r11.x, r27.x, r31.y, r11.x
1460[668b8044_0044606c] dp2acc.mixed.low r17.x, r27.x, r5.w, r17.x
1461[66998077_00776002] dp2acc.mixed.low r29.w, r0.z, r12.w, r29.w
1462[6690006b_006b606c] dp2acc.mixed.low r26.w, r27.x, r8.x, r26.w
1463[200cc002_0000006d] mov.u32u32 r0.z, r27.y
1464[66888069_0069606e] dp2acc.mixed.low r26.y, r27.z, r4.y, r26.y
1465[6425044a_00163006] shrm r18.z, 6, r18.z, r5.z
1466[6427044e_00163006] shrm r19.z, 6, r19.z, r5.z
1467[66be802c_402c606c] dp2acc.mixed.high r11.x, r27.x, r31.y, r11.x
1468[668b8044_4044606c] dp2acc.mixed.high r17.x, r27.x, r5.w, r17.x
1469[66998001_40016002] dp2acc.mixed.high r0.y, r0.z, r12.w, r0.y
1470[6690006c_406b606c] dp2acc.mixed.high r27.x, r27.x, r8.x, r26.w
1471[200cc002_00000071] mov.u32u32 r0.z, r28.y
1472[66888011_4069606e] dp2acc.mixed.high r4.y, r27.z, r4.y, r26.y
1473[c0060066_04c3c0af] ldg.a.u32 r25.z, g[r3.w+(r21.w<<2)], 4
1474[66a3002c_002c606d] dp2acc.mixed.low r11.x, r27.y, r17.z, r11.x
1475[66a50044_0044606d] dp2acc.mixed.low r17.x, r27.y, r18.z, r17.x
1476[66a7006c_006c606d] dp2acc.mixed.low r27.x, r27.y, r19.z, r27.x
1477[66998033_40776002] dp2acc.mixed.high r12.w, r0.z, r12.w, r29.w
1478[200cc002_0000006f] mov.u32u32 r0.z, r27.w
1479[43900012_1020004b] and.b r4.z, r18.w, c8.x
1480[4390001c_1020004f] and.b r7.x, r19.w, c8.x
1481[66a3002c_402c606d] dp2acc.mixed.high r11.x, r27.y, r17.z, r11.x
1482[66a50044_4044606d] dp2acc.mixed.high r17.x, r27.y, r18.z, r17.x
1483[668a8011_00116002] dp2acc.mixed.low r4.y, r0.z, r5.y, r4.y
1484[66a7006d_406c606d] dp2acc.mixed.high r27.y, r27.y, r19.z, r27.x
1485[200cc002_0000006f] mov.u32u32 r0.z, r27.w
1486[66bc802c_002c6021] dp2acc.mixed.low r11.x, r8.y, r30.y, r11.x
1487[66890044_00446021] dp2acc.mixed.low r17.x, r8.y, r4.z, r17.x
1488[668e006d_006d6021] dp2acc.mixed.low r27.y, r8.y, r7.x, r27.y
1489[668a8015_40116002] dp2acc.mixed.high r5.y, r0.z, r5.y, r4.y
1490[200cc002_00000021] mov.u32u32 r0.z, r8.y
1491[66bc802c_402c6021] dp2acc.mixed.high r11.x, r8.y, r30.y, r11.x
1492[66890044_40446021] dp2acc.mixed.high r17.x, r8.y, r4.z, r17.x
1493[668d8032_0032606e] dp2acc.mixed.low r12.z, r27.z, r6.w, r12.z
1494[66b98001_00016002] dp2acc.mixed.low r0.y, r0.z, r28.w, r0.y
1495[200cc002_00000021] mov.u32u32 r0.z, r8.y
1496[668e0021_406d6021] dp2acc.mixed.high r8.y, r8.y, r7.x, r27.y
1497[c006006a_04c3c079] ldg.a.u32 r26.z, g[r3.w+(r15.x<<2)], 4
1498[668d806e_4032606e] dp2acc.mixed.high r27.z, r27.z, r6.w, r12.z
1499[66be0078_0078606f] dp2acc.mixed.low r30.x, r27.w, r31.x, r30.x
1500[668b8015_00156070] dp2acc.mixed.low r5.y, r28.x, r5.w, r5.y
1501[66b98001_40016002] dp2acc.mixed.high r0.y, r0.z, r28.w, r0.y
1502[668f806e_006e606f] dp2acc.mixed.low r27.z, r27.w, r7.w, r27.z
1503[66be007c_4078606f] dp2acc.mixed.high r31.x, r27.w, r31.x, r30.x
1504[668b8017_40156070] dp2acc.mixed.high r5.w, r28.x, r5.w, r5.y
1505[66928001_00016022] dp2acc.mixed.low r0.y, r8.z, r9.y, r0.y
1506[668f806f_406e606f] dp2acc.mixed.high r27.w, r27.w, r7.w, r27.z
1507[66be807c_007c6070] dp2acc.mixed.low r31.x, r28.x, r31.y, r31.x
1508[66a50017_00176071] dp2acc.mixed.low r5.w, r28.y, r18.z, r5.w
1509[66928001_40016022] dp2acc.mixed.high r0.y, r8.z, r9.y, r0.y
1510[6690006f_006f6070] dp2acc.mixed.low r27.w, r28.x, r8.x, r27.w
1511[66be807d_407c6070] dp2acc.mixed.high r31.y, r28.x, r31.y, r31.x
1512[66a5004a_40176071] dp2acc.mixed.high r18.z, r28.y, r18.z, r5.w
1513[66930001_00016023] dp2acc.mixed.low r0.y, r8.w, r9.z, r0.y
1514[66900070_406f6070] dp2acc.mixed.high r28.x, r28.x, r8.x, r27.w
1515[66a3007d_007d6071] dp2acc.mixed.low r31.y, r28.y, r17.z, r31.y
1516[64258429_00163002] shrm r10.y, 2, r18.w, r5.z
1517[6693802c_002c6022] dp2acc.mixed.low r11.x, r8.z, r9.w, r11.x
1518[66a70070_00706071] dp2acc.mixed.low r28.x, r28.y, r19.z, r28.x
1519[66a30046_407d6071] dp2acc.mixed.high r17.z, r28.y, r17.z, r31.y
1520[66930001_40016023] dp2acc.mixed.high r0.y, r8.w, r9.z, r0.y
1521[66948044_00446022] dp2acc.mixed.low r17.x, r8.z, r10.y, r17.x
1522[66a70071_40706071] dp2acc.mixed.high r28.y, r28.y, r19.z, r28.x
1523[6693802c_402c6022] dp2acc.mixed.high r11.x, r8.z, r9.w, r11.x
1524[669a0001_00016024] dp2acc.mixed.low r0.y, r9.x, r13.x, r0.y
1525[6425842a_00163004] shrm r10.z, 4, r18.w, r5.z
1526[66948044_40446022] dp2acc.mixed.high r17.x, r8.z, r10.y, r17.x
1527[6694002c_002c6023] dp2acc.mixed.low r11.x, r8.w, r10.x, r11.x
1528[669a0001_40016024] dp2acc.mixed.high r0.y, r9.x, r13.x, r0.y
1529[6425844b_00163006] shrm r18.w, 6, r18.w, r5.z
1530[66950044_00446023] dp2acc.mixed.low r17.x, r8.w, r10.z, r17.x
1531[6694002c_402c6023] dp2acc.mixed.high r11.x, r8.w, r10.x, r11.x
1532[43900013_1020004c] and.b r4.w, r19.x, c8.x
1533[6427842b_00163002] shrm r10.w, 2, r19.w, r5.z
1534[66950044_40446023] dp2acc.mixed.high r17.x, r8.w, r10.z, r17.x
1535[66a3802c_002c6024] dp2acc.mixed.low r11.x, r9.x, r17.w, r11.x
1536[64260437_00163002] shrm r13.w, 2, r19.x, r5.z
1537[66958021_00216022] dp2acc.mixed.low r8.y, r8.z, r10.w, r8.y
1538[66a58044_00446024] dp2acc.mixed.low r17.x, r9.x, r18.w, r17.x
1539[66a3802c_402c6024] dp2acc.mixed.high r11.x, r9.x, r17.w, r11.x
1540[6427842d_00163004] shrm r11.y, 4, r19.w, r5.z
1541[64240432_00163004] shrm r12.z, 4, r18.x, r5.z
1542[66a58044_40446024] dp2acc.mixed.high r17.x, r9.x, r18.w, r17.x
1543[66958022_40216022] dp2acc.mixed.high r8.z, r8.z, r10.w, r8.y
1544[64260438_00163004] shrm r14.x, 4, r19.x, r5.z
1545[6427844f_00163006] shrm r19.w, 6, r19.w, r5.z
1546[4390001d_10200050] and.b r7.y, r20.x, c8.x
1547[66968022_00226023] dp2acc.mixed.low r8.z, r8.w, r11.y, r8.z
1548[64280439_00163002] shrm r14.y, 2, r20.x, r5.z
1549[6428043a_00163004] shrm r14.z, 4, r20.x, r5.z
1550[64240448_00163006] shrm r18.x, 6, r18.x, r5.z
1551[66968023_40226023] dp2acc.mixed.high r8.w, r8.w, r11.y, r8.z
1552[6426044c_00163006] shrm r19.x, 6, r19.x, r5.z
1553[64280450_00163006] shrm r20.x, 6, r20.x, r5.z
1554[43900014_1020004d] and.b r5.x, r19.y, c8.x
1555[66a78023_00236024] dp2acc.mixed.low r8.w, r9.x, r19.w, r8.w
1556[4390001e_10200051] and.b r7.z, r20.y, c8.x
1557[64268443_00163002] shrm r16.w, 2, r19.y, r5.z
1558[64288452_00163002] shrm r20.z, 2, r20.y, r5.z
1559[66a78024_40236024] dp2acc.mixed.high r9.x, r9.x, r19.w, r8.w
1560[6426844e_00163004] shrm r19.z, 4, r19.y, r5.z
1561[64288453_00163004] shrm r20.w, 4, r20.y, r5.z
1562[6426844d_00163006] shrm r19.y, 6, r19.y, r5.z
1563[64288451_00163006] shrm r20.y, 6, r20.y, r5.z
1564[300cc002_00000059] (sy)mov.u32u32 r0.z, r22.y
1565[6689004a_004a6059] dp2acc.mixed.low r18.z, r22.y, r4.z, r18.z
1566[66bc8046_00466059] dp2acc.mixed.low r17.z, r22.y, r30.y, r17.z
1567[668e0071_00716059] dp2acc.mixed.low r28.y, r22.y, r7.x, r28.y
1568[66b98033_00336002] dp2acc.mixed.low r12.w, r0.z, r28.w, r12.w
1569[66890012_404a6059] dp2acc.mixed.high r4.z, r22.y, r4.z, r18.z
1570[66bc8079_40466059] dp2acc.mixed.high r30.y, r22.y, r30.y, r17.z
1571[200cc002_00000059] mov.u32u32 r0.z, r22.y
1572[668e0059_40716059] dp2acc.mixed.high r22.y, r22.y, r7.x, r28.y
1573[c006006e_04c3c0b1] ldg.a.u32 r27.z, g[r3.w+(r22.x<<2)], 4
1574[200cc011_0000005c] mov.u32u32 r4.y, r23.x
1575[66ba0001_00016062] dp2acc.mixed.low r0.y, r24.z, r29.x, r0.y
1576[66b98073_40336002] dp2acc.mixed.high r28.w, r0.z, r28.w, r12.w
1577[200cc002_00000063] mov.u32u32 r0.z, r24.w
1578[66898044_00446062] dp2acc.mixed.low r17.x, r24.z, r4.w, r17.x
1579[66ba0001_40016062] dp2acc.mixed.high r0.y, r24.z, r29.x, r0.y
1580[66928073_0073605a] dp2acc.mixed.low r28.w, r22.z, r9.y, r28.w
1581[66948012_0012605a] dp2acc.mixed.low r4.z, r22.z, r10.y, r4.z
1582[66938079_0079605a] dp2acc.mixed.low r30.y, r22.z, r9.w, r30.y
1583[66978001_00016002] dp2acc.mixed.low r0.y, r0.z, r11.w, r0.y
1584[66928025_4073605a] dp2acc.mixed.high r9.y, r22.z, r9.y, r28.w
1585[200cc002_00000063] mov.u32u32 r0.z, r24.w
1586[66958059_0059605a] dp2acc.mixed.low r22.y, r22.z, r10.w, r22.y
1587[66898044_40446062] dp2acc.mixed.high r17.x, r24.z, r4.w, r17.x
1588[66930025_0025605b] dp2acc.mixed.low r9.y, r22.w, r9.z, r9.y
1589[66978001_40016002] dp2acc.mixed.high r0.y, r0.z, r11.w, r0.y
1590[200cc002_00000065] mov.u32u32 r0.z, r25.y
1591[66948029_4012605a] dp2acc.mixed.high r10.y, r22.z, r10.y, r4.z
1592[66930026_4025605b] dp2acc.mixed.high r9.z, r22.w, r9.z, r9.y
1593[66980001_00016064] dp2acc.mixed.low r0.y, r25.x, r12.x, r0.y
1594[66938027_4079605a] dp2acc.mixed.high r9.w, r22.z, r9.w, r30.y
1595[669b8044_00446063] dp2acc.mixed.low r17.x, r24.w, r13.w, r17.x
1596[669a0026_00266011] dp2acc.mixed.low r9.z, r4.y, r13.x, r9.z
1597[200cc011_0000005c] mov.u32u32 r4.y, r23.x
1598[66980001_40016064] dp2acc.mixed.high r0.y, r25.x, r12.x, r0.y
1599[6695805a_4059605a] dp2acc.mixed.high r22.z, r22.z, r10.w, r22.y
1600[66950029_0029605b] dp2acc.mixed.low r10.y, r22.w, r10.z, r10.y
1601[669a0034_40266011] dp2acc.mixed.high r13.x, r4.y, r13.x, r9.z
1602[200cc011_00000062] mov.u32u32 r4.y, r24.z
1603[669a8001_00016002] dp2acc.mixed.low r0.y, r0.z, r13.y, r0.y
1604[200cc002_00000065] mov.u32u32 r0.z, r25.y
1605[66940027_0027605b] dp2acc.mixed.low r9.w, r22.w, r10.x, r9.w
1606[66bd002c_002c6011] dp2acc.mixed.low r11.x, r4.y, r30.z, r11.x
1607[200cc011_00000062] mov.u32u32 r4.y, r24.z
1608[669b8044_40446063] dp2acc.mixed.high r17.x, r24.w, r13.w, r17.x
1609[6696805a_005a605b] dp2acc.mixed.low r22.z, r22.w, r11.y, r22.z
1610[669a8001_40016002] dp2acc.mixed.high r0.y, r0.z, r13.y, r0.y
1611[66bd002c_402c6011] dp2acc.mixed.high r11.x, r4.y, r30.z, r11.x
1612[200cc011_00000064] mov.u32u32 r4.y, r25.x
1613[6695002a_4029605b] dp2acc.mixed.high r10.z, r22.w, r10.z, r10.y
1614[66940028_4027605b] dp2acc.mixed.high r10.x, r22.w, r10.x, r9.w
1615[6698802c_002c6063] dp2acc.mixed.low r11.x, r24.w, r12.y, r11.x
1616[66ba8001_0001606a] dp2acc.mixed.low r0.y, r26.z, r29.y, r0.y
1617[6696805b_405a605b] dp2acc.mixed.high r22.w, r22.w, r11.y, r22.z
1618[66a5802a_002a605c] dp2acc.mixed.low r10.z, r23.x, r18.w, r10.z
1619[6698802c_402c6063] dp2acc.mixed.high r11.x, r24.w, r12.y, r11.x
1620[66a38028_0028605c] dp2acc.mixed.low r10.x, r23.x, r17.w, r10.x
1621[66ba8001_4001606a] dp2acc.mixed.high r0.y, r26.z, r29.y, r0.y
1622[66a7805b_005b605c] dp2acc.mixed.low r22.w, r23.x, r19.w, r22.w
1623[6699002c_002c6011] dp2acc.mixed.low r11.x, r4.y, r12.z, r11.x
1624[200cc011_00000064] mov.u32u32 r4.y, r25.x
1625[66a5804b_402a605c] dp2acc.mixed.high r18.w, r23.x, r18.w, r10.z
1626[66a38047_4028605c] dp2acc.mixed.high r17.w, r23.x, r17.w, r10.x
1627[669f0001_0001606b] dp2acc.mixed.low r0.y, r26.w, r15.z, r0.y
1628[669c0044_00446011] dp2acc.mixed.low r17.x, r4.y, r14.x, r17.x
1629[200cc011_00000064] mov.u32u32 r4.y, r25.x
1630[66a7805c_405b605c] dp2acc.mixed.high r23.x, r23.x, r19.w, r22.w
1631[668e8024_00246062] dp2acc.mixed.low r9.x, r24.z, r7.y, r9.x
1632[6689804b_004b6066] dp2acc.mixed.low r18.w, r25.z, r4.w, r18.w
1633[6699002c_402c6011] dp2acc.mixed.high r11.x, r4.y, r12.z, r11.x
1634[200cc011_00000064] mov.u32u32 r4.y, r25.x
1635[66bd0047_00476066] dp2acc.mixed.low r17.w, r25.z, r30.z, r17.w
1636[669f0001_4001606b] dp2acc.mixed.high r0.y, r26.w, r15.z, r0.y
1637[668e805c_005c6066] dp2acc.mixed.low r23.x, r25.z, r7.y, r23.x
1638[669c0044_40446011] dp2acc.mixed.high r17.x, r4.y, r14.x, r17.x
1639[200cc011_00000066] mov.u32u32 r4.y, r25.z
1640[200cc002_00000067] mov.u32u32 r0.z, r25.w
1641[668e8062_40246062] dp2acc.mixed.high r24.z, r24.z, r7.y, r9.x
1642[66898013_404b6066] dp2acc.mixed.high r4.w, r25.z, r4.w, r18.w
1643[66ba0034_00346011] dp2acc.mixed.low r13.x, r4.y, r29.x, r13.x
1644[200cc011_00000066] mov.u32u32 r4.y, r25.z
1645[66bd007a_40476066] dp2acc.mixed.high r30.z, r25.z, r30.z, r17.w
1646[669f8001_0001606c] dp2acc.mixed.low r0.y, r27.x, r15.w, r0.y
1647[668e8066_405c6066] dp2acc.mixed.high r25.z, r25.z, r7.y, r23.x
1648[66ba0074_40346011] dp2acc.mixed.high r29.x, r4.y, r29.x, r13.x
1649[669c8062_00626063] dp2acc.mixed.low r24.z, r24.w, r14.y, r24.z
1650[669b8013_00136002] dp2acc.mixed.low r4.w, r0.z, r13.w, r4.w
1651[6698807a_007a6067] dp2acc.mixed.low r30.z, r25.w, r12.y, r30.z
1652[669f8001_4001606c] dp2acc.mixed.high r0.y, r27.x, r15.w, r0.y
1653[669c8066_00666067] dp2acc.mixed.low r25.z, r25.w, r14.y, r25.z
1654[66978074_00746067] dp2acc.mixed.low r29.x, r25.w, r11.w, r29.x
1655[200cc002_00000067] mov.u32u32 r0.z, r25.w
1656[669c8063_40626063] dp2acc.mixed.high r24.w, r24.w, r14.y, r24.z
1657[66988031_407a6067] dp2acc.mixed.high r12.y, r25.w, r12.y, r30.z
1658[669b0001_0001606d] dp2acc.mixed.low r0.y, r27.y, r13.z, r0.y
1659[6697802f_40746067] dp2acc.mixed.high r11.w, r25.w, r11.w, r29.x
1660[669b8037_40136002] dp2acc.mixed.high r13.w, r0.z, r13.w, r4.w
1661[669c8067_40666067] dp2acc.mixed.high r25.w, r25.w, r14.y, r25.z
1662[66a4002c_002c6065] dp2acc.mixed.low r11.x, r25.y, r18.x, r11.x
1663[669d0063_00636064] dp2acc.mixed.low r24.w, r25.x, r14.z, r24.w
1664[66990031_00316068] dp2acc.mixed.low r12.y, r26.x, r12.z, r12.y
1665[669b0001_4001606d] dp2acc.mixed.high r0.y, r27.y, r13.z, r0.y
1666[6698002f_002f6068] dp2acc.mixed.low r11.w, r26.x, r12.x, r11.w
1667[669c0037_00376068] dp2acc.mixed.low r13.w, r26.x, r14.x, r13.w
1668[669d0067_00676068] dp2acc.mixed.low r25.w, r26.x, r14.z, r25.w
1669[66a60044_00446065] dp2acc.mixed.low r17.x, r25.y, r19.x, r17.x
1670[66a4002c_402c6065] dp2acc.mixed.high r11.x, r25.y, r18.x, r11.x
1671[669d0064_40636064] dp2acc.mixed.high r25.x, r25.x, r14.z, r24.w
1672[66990032_40316068] dp2acc.mixed.high r12.z, r26.x, r12.z, r12.y
1673[42500001_00c90001] sub.u r0.y, r0.y, r50.y
1674[66980030_402f6068] dp2acc.mixed.high r12.x, r26.x, r12.x, r11.w
1675[669c0038_40376068] dp2acc.mixed.high r14.x, r26.x, r14.x, r13.w
1676[669d0068_40676068] dp2acc.mixed.high r26.x, r26.x, r14.z, r25.w
1677[200cc011_0000006a] mov.u32u32 r4.y, r26.z
1678[66a60044_40446065] dp2acc.mixed.high r17.x, r25.y, r19.x, r17.x
1679[66bd802c_002c606a] dp2acc.mixed.low r11.x, r26.z, r30.w, r11.x
1680[66a80064_00646065] dp2acc.mixed.low r25.x, r25.y, r20.x, r25.x
1681[66a40032_00326069] dp2acc.mixed.low r12.z, r26.y, r18.x, r12.z
1682[20144001_00000001] cov.s32f32 r0.y, r0.y
1683[669a8030_00306069] dp2acc.mixed.low r12.x, r26.y, r13.y, r12.x
1684[66a60038_00386069] dp2acc.mixed.low r14.x, r26.y, r19.x, r14.x
1685[66a80068_00686069] dp2acc.mixed.low r26.x, r26.y, r20.x, r26.x
1686[668a0044_00446011] dp2acc.mixed.low r17.x, r4.y, r5.x, r17.x
1687[66bd802c_402c606a] dp2acc.mixed.high r11.x, r26.z, r30.w, r11.x
1688[66a80065_40646065] dp2acc.mixed.high r25.y, r25.y, r20.x, r25.x
1689[66a40048_40326069] dp2acc.mixed.high r18.x, r26.y, r18.x, r12.z
1690[6397000d_000d0001] mad.f32 r3.y, r0.y, r11.z, r3.y
1691[669a8035_40306069] dp2acc.mixed.high r13.y, r26.y, r13.y, r12.x
1692[66a6004c_40386069] dp2acc.mixed.high r19.x, r26.y, r19.x, r14.x
1693[200cc011_0000006a] mov.u32u32 r4.y, r26.z
1694[300cc001_0000006e] (sy)mov.u32u32 r0.y, r27.z
1695[66a80069_40686069] dp2acc.mixed.high r26.y, r26.y, r20.x, r26.x
1696[66a0002c_002c606b] dp2acc.mixed.low r11.x, r26.w, r16.x, r11.x
1697[668f0065_0065606a] dp2acc.mixed.low r25.y, r26.z, r7.z, r25.y
1698[66bd8048_0048606e] dp2acc.mixed.low r18.x, r27.z, r30.w, r18.x
1699[66ba8035_0035606e] dp2acc.mixed.low r13.y, r27.z, r29.y, r13.y
1700[668a0044_40446011] dp2acc.mixed.high r17.x, r4.y, r5.x, r17.x
1701[668a004c_004c6001] dp2acc.mixed.low r19.x, r0.y, r5.x, r19.x
1702[668f0069_0069606e] dp2acc.mixed.low r26.y, r27.z, r7.z, r26.y
1703[200cc001_0000006e] mov.u32u32 r0.y, r27.z
1704[66a0002c_402c606b] dp2acc.mixed.high r11.x, r26.w, r16.x, r11.x
1705[668f006a_4065606a] dp2acc.mixed.high r26.z, r26.z, r7.z, r25.y
1706[66bd807b_4048606e] dp2acc.mixed.high r30.w, r27.z, r30.w, r18.x
1707[66ba8075_4035606e] dp2acc.mixed.high r29.y, r27.z, r29.y, r13.y
1708[66a18044_0044606b] dp2acc.mixed.low r17.x, r26.w, r16.w, r17.x
1709[200cc011_0000006c] mov.u32u32 r4.y, r27.x
1710[668a0014_404c6001] dp2acc.mixed.high r5.x, r0.y, r5.x, r19.x
1711[668f006e_4069606e] dp2acc.mixed.high r27.z, r27.z, r7.z, r26.y
1712[66a9006a_006a606b] dp2acc.mixed.low r26.z, r26.w, r20.z, r26.z
1713[66a0007b_007b606f] dp2acc.mixed.low r30.w, r27.w, r16.x, r30.w
1714[669f0075_0075606f] dp2acc.mixed.low r29.y, r27.w, r15.z, r29.y
1715[66a18044_4044606b] dp2acc.mixed.high r17.x, r26.w, r16.w, r17.x
1716[66a1002c_002c6011] dp2acc.mixed.low r11.x, r4.y, r16.z, r11.x
1717[66a18014_0014606f] dp2acc.mixed.low r5.x, r27.w, r16.w, r5.x
1718[66a9006e_006e606f] dp2acc.mixed.low r27.z, r27.w, r20.z, r27.z
1719[200cc011_0000006c] mov.u32u32 r4.y, r27.x
1720[200cc001_00000070] mov.u32u32 r0.y, r28.x
1721[66a00040_407b606f] dp2acc.mixed.high r16.x, r27.w, r16.x, r30.w
1722[669f003e_4075606f] dp2acc.mixed.high r15.z, r27.w, r15.z, r29.y
1723[66a9006b_406a606b] dp2acc.mixed.high r26.w, r26.w, r20.z, r26.z
1724[66a18043_4014606f] dp2acc.mixed.high r16.w, r27.w, r16.w, r5.x
1725[66a70044_00446011] dp2acc.mixed.low r17.x, r4.y, r19.z, r17.x
1726[66a9006f_406e606f] dp2acc.mixed.high r27.w, r27.w, r20.z, r27.z
1727[200cc011_0000006c] mov.u32u32 r4.y, r27.x
1728[66a10040_00406001] dp2acc.mixed.low r16.x, r0.y, r16.z, r16.x
1729[669f803e_003e6070] dp2acc.mixed.low r15.z, r28.x, r15.w, r15.z
1730[66a9806b_006b606c] dp2acc.mixed.low r26.w, r27.x, r20.w, r26.w
1731[66a70043_00436070] dp2acc.mixed.low r16.w, r28.x, r19.z, r16.w
1732[66a9806f_006f6070] dp2acc.mixed.low r27.w, r28.x, r20.w, r27.w
1733[66a1002c_402c6011] dp2acc.mixed.high r11.x, r4.y, r16.z, r11.x
1734[200cc001_00000070] mov.u32u32 r0.y, r28.x
1735[200cc011_0000006c] mov.u32u32 r4.y, r27.x
1736[669f803f_403e6070] dp2acc.mixed.high r15.w, r28.x, r15.w, r15.z
1737[66a9806c_406b606c] dp2acc.mixed.high r27.x, r27.x, r20.w, r26.w
1738[66a10042_40406001] dp2acc.mixed.high r16.z, r0.y, r16.z, r16.x
1739[66a70044_40446011] dp2acc.mixed.high r17.x, r4.y, r19.z, r17.x
1740[66a7004e_40436070] dp2acc.mixed.high r19.z, r28.x, r19.z, r16.w
1741[66a98070_406f6070] dp2acc.mixed.high r28.x, r28.x, r20.w, r27.w
1742[66a4802c_002c606d] dp2acc.mixed.low r11.x, r27.y, r18.y, r11.x
1743[669b003f_003f6071] dp2acc.mixed.low r15.w, r28.y, r13.z, r15.w
1744[66a8806c_006c606d] dp2acc.mixed.low r27.x, r27.y, r20.y, r27.x
1745[66a48042_00426071] dp2acc.mixed.low r16.z, r28.y, r18.y, r16.z
1746[66a68044_0044606d] dp2acc.mixed.low r17.x, r27.y, r19.y, r17.x
1747[66a6804e_004e6071] dp2acc.mixed.low r19.z, r28.y, r19.y, r19.z
1748[66a88070_00706071] dp2acc.mixed.low r28.x, r28.y, r20.y, r28.x
1749[66a4802c_402c606d] dp2acc.mixed.high r11.x, r27.y, r18.y, r11.x
1750[669b0036_403f6071] dp2acc.mixed.high r13.z, r28.y, r13.z, r15.w
1751[66a68044_4044606d] dp2acc.mixed.high r17.x, r27.y, r19.y, r17.x
1752[66a48049_40426071] dp2acc.mixed.high r18.y, r28.y, r18.y, r16.z
1753[66a8806d_406c606d] dp2acc.mixed.high r27.y, r27.y, r20.y, r27.x
1754[66a6804d_404e6071] dp2acc.mixed.high r19.y, r28.y, r19.y, r19.z
1755[66a88071_40706071] dp2acc.mixed.high r28.y, r28.y, r20.y, r28.x
1756[4250002c_00c9002c] sub.u r11.x, r11.x, r50.y
1757[42500036_00db0036] sub.u r13.z, r13.z, r54.w
1758[42500044_00c90044] sub.u r17.x, r17.x, r50.y
1759[42500049_00db0049] sub.u r18.y, r18.y, r54.w
1760[4250006d_00c9006d] sub.u r27.y, r27.y, r50.y
1761[4250004d_00db004d] sub.u r19.y, r19.y, r54.w
1762[42500071_00db0071] sub.u r28.y, r28.y, r54.w
1763[2014402c_0000002c] cov.s32f32 r11.x, r11.x
1764[20144036_00000036] cov.s32f32 r13.z, r13.z
1765[20144044_00000044] cov.s32f32 r17.x, r17.x
1766[20144049_00000049] cov.s32f32 r18.y, r18.y
1767[2014406d_0000006d] cov.s32f32 r27.y, r27.y
1768[2014404d_0000004d] cov.s32f32 r19.y, r19.y
1769[20144071_00000071] cov.s32f32 r28.y, r28.y
1770[639e800b_000b002c] mad.f32 r2.w, r11.x, r15.y, r2.w
1771[63af000c_000c0036] mad.f32 r3.x, r13.z, r23.z, r3.x
1772[63a28009_00090044] mad.f32 r2.y, r17.x, r17.y, r2.y
1773[63af800a_000a0049] mad.f32 r2.z, r18.y, r23.w, r2.z
1774[63a08007_0007006d] mad.f32 r1.w, r27.y, r16.y, r1.w
1775[63b00008_0008004d] mad.f32 r2.x, r19.y, r24.x, r2.x
1776[63b08006_00060071] mad.f32 r1.z, r28.y, r24.y, r1.z
1777[01000000_fffff92e] jump #l31
1778[429808f8_100a0005] l1778:
1778[429808f8_100a0005] (nop3) cmps.u.lt p0.x, r1.y, c2.z
1779[00000200_00000000] (rpt2)nop
1780[06820000_00000000] predt
1781[46f000d7_2010100c] shr.b r53.w, c3.x, 16
1782[465000d8_100c00c1] mull.u r54.x, r48.y, c3.x
1783[46f000d9_201000c1] shr.b r54.y, r48.y, 16
1784[465000d7_00d700c1] mull.u r53.w, r48.y, r53.w
1785[465000d9_00d9100c] mull.u r54.y, c3.x, r54.y
1786[46d000d7_201000d7] shl.b r53.w, r53.w, 16
1787[46d000d9_201000d9] shl.b r54.y, r54.y, 16
1788[421000d7_00d800d7] add.u r53.w, r53.w, r54.x
1789[421000d9_00d700d9] add.u r54.y, r54.y, r53.w
1790[46d00072_20020000] shl.b r28.z, r0.x, 2
1791[202cc073_00000006] mov.u32u32 r28.w, c1.z
1792[202cc074_00000007] mov.u32u32 r29.x, c1.w
1793[00000000_00000000] nop
1794[42181872_007200d9] (ss)(nop3) add.u r28.z, r54.y, r28.z
1795[00000200_00000000] (rpt2)nop
1796[c0d6e772_0180001a] stg.a.u32 g[r28.w+(r28.z<<2)], r3.y, 1
1797[07820000_00000000] prede
1798[00000600_00000000] (rpt6)nop
1799[42100075_20010005] add.u r29.y, r1.y, 1
1800[42100076_20020005] add.u r29.z, r1.y, 2
1801[42100877_20030005] (nop1) add.u r29.w, r1.y, 3
1802[42904002_100a0075] cmps.u.lt hr0.z, r29.y, c2.z
1803[429000f8_100a0075] cmps.u.lt p0.x, r29.y, c2.z
1804[42904903_100a0076] (rpt1)cmps.u.lt hr0.w, (r)r29.z, c2.z
1805[00000300_00000000] (rpt3)nop
1806[06820000_00000000] predt
1807[46f000da_2010100c] shr.b r54.z, c3.x, 16
1808[465000db_100c00c1] mull.u r54.w, r48.y, c3.x
1809[46f000dc_201000c1] shr.b r55.x, r48.y, 16
1810[465000da_00da00c1] mull.u r54.z, r48.y, r54.z
1811[465000dc_00dc100c] mull.u r55.x, c3.x, r55.x
1812[46d000da_201000da] shl.b r54.z, r54.z, 16
1813[46d000dc_201000dc] shl.b r55.x, r55.x, 16
1814[421000da_00db00da] add.u r54.z, r54.z, r54.w
1815[421000dc_00da00dc] add.u r55.x, r55.x, r54.z
1816[421000dc_200100dc] add.u r55.x, r55.x, 1
1817[46d00003_20020000] shl.b r0.w, r0.x, 2
1818[202cc00e_00000007] mov.u32u32 r3.z, c1.w
1819[202cd00d_00000006] (ss)mov.u32u32 r3.y, c1.z
1820[00000000_00000000] nop
1821[42180803_000300dc] (nop3) add.u r0.w, r55.x, r0.w
1822[00000200_00000000] (rpt2)nop
1823[c0d61b03_01800016] stg.a.u32 g[r3.y+(r0.w<<2)], r2.w, 1
1824[07820000_00000000] prede
1825[00000600_00000000] (rpt6)nop
1826[429808f8_100a0076] (nop3) cmps.u.lt p0.x, r29.z, c2.z
1827[00000200_00000000] (rpt2)nop
1828[06820000_00000000] predt
1829[46f000dd_2010100c] shr.b r55.y, c3.x, 16
1830[465000de_100c00c1] mull.u r55.z, r48.y, c3.x
1831[46f000df_201000c1] shr.b r55.w, r48.y, 16
1832[465000dd_00dd00c1] mull.u r55.y, r48.y, r55.y
1833[465000df_00df100c] mull.u r55.w, c3.x, r55.w
1834[46d000dd_201000dd] shl.b r55.y, r55.y, 16
1835[46d000df_201000df] shl.b r55.w, r55.w, 16
1836[421000dd_00de00dd] add.u r55.y, r55.y, r55.z
1837[421000df_00dd00df] add.u r55.w, r55.w, r55.y
1838[421000df_200200df] add.u r55.w, r55.w, 2
1839[46d0000f_20020000] shl.b r3.w, r0.x, 2
1840[202cc010_00000006] mov.u32u32 r4.x, c1.z
1841[202cc011_00000007] mov.u32u32 r4.y, c1.w
1842[00000000_00000000] nop
1843[4218180f_000f00df] (ss)(nop3) add.u r3.w, r55.w, r3.w
1844[00000200_00000000] (rpt2)nop
1845[c0d6210f_01800012] stg.a.u32 g[r4.x+(r3.w<<2)], r2.y, 1
1846[07820000_00000000] prede
1847[00000600_00000000] (rpt6)nop
1848[429808f8_100a0077] (nop3) cmps.u.lt p0.x, r29.w, c2.z
1849[00000200_00000000] (rpt2)nop
1850[06820000_00000000] predt
1851[46f000c0_2010100c] shr.b r48.x, c3.x, 16
1852[465000c2_100c00c1] mull.u r48.z, r48.y, c3.x
1853[465000c0_00c000c1] mull.u r48.x, r48.y, r48.x
1854[46d000c0_201000c0] shl.b r48.x, r48.x, 16
1855[46f000c1_201000c1] shr.b r48.y, r48.y, 16
1856[421000c0_00c200c0] add.u r48.x, r48.x, r48.z
1857[465000c1_00c1100c] mull.u r48.y, c3.x, r48.y
1858[46d000c1_201000c1] shl.b r48.y, r48.y, 16
1859[421000c1_00c000c1] add.u r48.y, r48.y, r48.x
1860[421000c1_200300c1] add.u r48.y, r48.y, 3
1861[46d00012_20020000] shl.b r4.z, r0.x, 2
1862[202cc013_00000006] mov.u32u32 r4.w, c1.z
1863[202cc014_00000007] mov.u32u32 r5.x, c1.w
1864[00000000_00000000] nop
1865[42181812_001200c1] (ss)(nop3) add.u r4.z, r48.y, r4.z
1866[00000200_00000000] (rpt2)nop
1867[c0d62712_0180000e] stg.a.u32 g[r4.w+(r4.z<<2)], r1.w, 1
1868[07820000_00000000] prede
1869[00000600_00000000] (rpt6)nop
1870[429040c6_100b00c6] cmps.u.lt hr49.z, r49.z, c2.w
1871[429000fa_100a0005] cmps.u.lt p0.z, r1.y, c2.z
1872[42ad18f9_200000c6] (ss)(nop3) cmps.s.ne p0.y, hr49.z, h(0)
1873[00000200_00000000] (rpt2)nop
1874[00b0a020_00000011] brao !p0.y, !p0.z, #l1891
1875[46f000c4_2010100c] shr.b r49.x, c3.x, 16
1876[465000c5_100c00c6] mull.u r49.y, r49.z, c3.x
1877[46f000c7_201000c6] shr.b r49.w, r49.z, 16
1878[465000c4_00c400c6] mull.u r49.x, r49.z, r49.x
1879[465000c7_00c7100c] mull.u r49.w, c3.x, r49.w
1880[46d000c4_201000c4] shl.b r49.x, r49.x, 16
1881[46d000c7_201000c7] shl.b r49.w, r49.w, 16
1882[421000c4_00c500c4] add.u r49.x, r49.x, r49.y
1883[421000c7_00c400c7] add.u r49.w, r49.w, r49.x
1884[46d00015_20020000] shl.b r5.y, r0.x, 2
1885[202cc016_00000006] mov.u32u32 r5.z, c1.z
1886[202cc017_00000007] mov.u32u32 r5.w, c1.w
1887[00000000_00000000] nop
1888[42181815_001500c7] (ss)(nop3) add.u r5.y, r49.w, r5.y
1889[00000200_00000000] (rpt2)nop
1890[c0d62d15_01800018] stg.a.u32 g[r5.z+(r5.y<<2)], r3.x, 1
1891[4b8808f8_000200c6] l1891:
1891[4b8808f8_000200c6] (jp)(nop3) and.b p0.x, hr49.z, hr0.z
1892[00000200_00000000] (rpt2)nop
1893[06820000_00000000] predt
1894[46f000c8_2010100c] shr.b r50.x, c3.x, 16
1895[465000c9_100c00c6] mull.u r50.y, r49.z, c3.x
1896[46f000ca_201000c6] shr.b r50.z, r49.z, 16
1897[465000c8_00c800c6] mull.u r50.x, r49.z, r50.x
1898[465000ca_00ca100c] mull.u r50.z, c3.x, r50.z
1899[46d000c8_201000c8] shl.b r50.x, r50.x, 16
1900[46d000ca_201000ca] shl.b r50.z, r50.z, 16
1901[421000c8_00c900c8] add.u r50.x, r50.x, r50.y
1902[421000ca_00c800ca] add.u r50.z, r50.z, r50.x
1903[421000ca_200100ca] add.u r50.z, r50.z, 1
1904[46d00018_20020000] shl.b r6.x, r0.x, 2
1905[202cc019_00000006] mov.u32u32 r6.y, c1.z
1906[202cc01a_00000007] mov.u32u32 r6.z, c1.w
1907[00000000_00000000] nop
1908[42181818_001800ca] (ss)(nop3) add.u r6.x, r50.z, r6.x
1909[00000200_00000000] (rpt2)nop
1910[c0d63318_01800014] stg.a.u32 g[r6.y+(r6.x<<2)], r2.z, 1
1911[07820000_00000000] prede
1912[00000600_00000000] (rpt6)nop
1913[438808f8_000300c6] (nop3) and.b p0.x, hr49.z, hr0.w
1914[00000200_00000000] (rpt2)nop
1915[06820000_00000000] predt
1916[46f000cb_2010100c] shr.b r50.w, c3.x, 16
1917[465000cc_100c00c6] mull.u r51.x, r49.z, c3.x
1918[46f000cd_201000c6] shr.b r51.y, r49.z, 16
1919[465000cb_00cb00c6] mull.u r50.w, r49.z, r50.w
1920[465000cd_00cd100c] mull.u r51.y, c3.x, r51.y
1921[46d000cb_201000cb] shl.b r50.w, r50.w, 16
1922[46d000cd_201000cd] shl.b r51.y, r51.y, 16
1923[421000cb_00cc00cb] add.u r50.w, r50.w, r51.x
1924[421000cd_00cb00cd] add.u r51.y, r51.y, r50.w
1925[421000cd_200200cd] add.u r51.y, r51.y, 2
1926[46d0001b_20020000] shl.b r6.w, r0.x, 2
1927[202cc01c_00000006] mov.u32u32 r7.x, c1.z
1928[202cc01d_00000007] mov.u32u32 r7.y, c1.w
1929[00000000_00000000] nop
1930[4218181b_001b00cd] (ss)(nop3) add.u r6.w, r51.y, r6.w
1931[00000200_00000000] (rpt2)nop
1932[c0d6391b_01800010] stg.a.u32 g[r7.x+(r6.w<<2)], r2.x, 1
1933[07820000_00000000] prede
1934[00000600_00000000] (rpt6)nop
1935[438808f8_000400c6] (nop3) and.b p0.x, hr49.z, hr1.x
1936[00000200_00000000] (rpt2)nop
1937[06820000_00000000] predt
1938[46f000ce_2010100c] shr.b r51.z, c3.x, 16
1939[465000cf_100c00c6] mull.u r51.w, r49.z, c3.x
1940[465000ce_00ce00c6] mull.u r51.z, r49.z, r51.z
1941[46d000ce_201000ce] shl.b r51.z, r51.z, 16
1942[46f000c6_201000c6] shr.b r49.z, r49.z, 16
1943[421000ce_00cf00ce] add.u r51.z, r51.z, r51.w
1944[465000c6_00c6100c] mull.u r49.z, c3.x, r49.z
1945[46d000c6_201000c6] shl.b r49.z, r49.z, 16
1946[421000c6_00ce00c6] add.u r49.z, r49.z, r51.z
1947[421000c6_200300c6] add.u r49.z, r49.z, 3
1948[46d00000_20020000] shl.b r0.x, r0.x, 2
1949[202cc01e_00000006] mov.u32u32 r7.z, c1.z
1950[202cc01f_00000007] mov.u32u32 r7.w, c1.w
1951[00000000_00000000] nop
1952[42181800_000000c6] (ss)(nop3) add.u r0.x, r49.z, r0.x
1953[00000200_00000000] (rpt2)nop
1954[c0d63d00_0180000c] stg.a.u32 g[r7.z+(r0.x<<2)], r1.z, 1
1955[07820000_00000000] prede
1956[08000600_00000000] l1956:
1956[08000600_00000000] (jp)(rpt6)nop
1957[03000000_00000000] end
1958[00000000_00000000] nop
1959[00000000_00000000] nop
1960[00000000_00000000] nop
1961[00000000_00000000] nop
1962[00000000_00000000] nop
1963[00000000_00000000] nop
1964[00000000_00000000] nop
1965[00000000_00000000] nop
1966[00000000_00000000] nop
1967[00000000_00000000] nop
