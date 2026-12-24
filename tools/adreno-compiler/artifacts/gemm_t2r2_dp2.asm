  0[03820000_00000008] shps #l8
  1[02820000_00000007] getone #l8
  2[421000c3_27ff100b] add.u r48.w, c2.w, -1
  3[46f000c4_20011009] shr.b r49.x, c2.y, 1
  4[00001000_00000000] (ss)nop
  5[c7060010_01800186] stc.u32 c[16], r48.w, 1
  6[c7060011_01800188] stc.u32 c[17], r49.x, 1
  7[14021000_00000000] (sy)(ss)shpe
  8[4ed000c0_200600c0] l8:
  8[4ed000c0_200600c0] (jp)shl.b r48.x, r48.x, 6
  9[46d000c1_200200c1] shl.b r48.y, r48.y, 2
 10[429340ca_100b00c1] cmps.u.ge hr50.z, r48.y, c2.w
 11[20244003_00000008] mov.f32f32 r0.w, c2.x
 12[204cc004_00000000] mov.u32u32 r1.x, 0
 13[42101000_000000c0] (ss)add.u r0.x, r48.x, r0.x
 14[200cc005_000000c1] mov.u32u32 r1.y, r48.y
 15[42a508fa_200000ca] (nop1) cmps.s.ne p0.z, hr50.z, h(0)
 16[46d80806_20010000] (nop3) shl.b r1.z, r0.x, 1
 17[429b08f9_100a0006] (nop3) cmps.u.ge p0.y, r1.z, c2.z
 18[00000200_00000000] (rpt2)nop
 19[00c04020_000007bb] brao p0.z, p0.y, #l1998
 20[421000c6_200100c1] add.u r49.z, r48.y, 1
 21[421000c7_200200c1] add.u r49.w, r48.y, 2
 22[421000c8_200300c1] add.u r50.x, r48.y, 3
 23[204cc0cc_00000000] mov.u32u32 r51.x, 0
 24[42d00ac9_101000c6] (rpt2)min.u r50.y, (r)r49.z, c4.x
 25[42100000_00001011] add.u r0.x, c4.y, r0.x
 26[204cc007_00000000] mov.u32u32 r1.w, 0
 27[204cc00e_00000000] mov.u32u32 r3.z, 0
 28[204cc00d_00000000] mov.u32u32 r3.y, 0
 29[204cc00c_00000000] mov.u32u32 r3.x, 0
 30[204cc00b_00000000] mov.u32u32 r2.w, 0
 31[204cc00a_00000000] mov.u32u32 r2.z, 0
 32[204cc009_00000000] mov.u32u32 r2.y, 0
 33[204cc008_00000000] mov.u32u32 r2.x, 0
 34[429340da_100800cc] l34:
 34[429340da_100800cc] cmps.u.ge hr54.z, r51.x, c2.x
 35[42ad18f9_200000da] (ss)(nop3) cmps.s.ne p0.y, hr54.z, h(0)
 36[00000200_00000000] (rpt2)nop
 37[00a00000_000006fa] br p0.y, #l1823
 38[46f000ce_20101008] shr.b r51.z, c2.x, 16
 39[465000cf_100800c1] mull.u r51.w, r48.y, c2.x
 40[46f000d0_201000c1] shr.b r52.x, r48.y, 16
 41[465000ce_00ce00c1] mull.u r51.z, r48.y, r51.z
 42[465000d0_00d01008] mull.u r52.x, c2.x, r52.x
 43[46d000ce_201000ce] shl.b r51.z, r51.z, 16
 44[46d000d0_201000d0] shl.b r52.x, r52.x, 16
 45[421000ce_00cf00ce] add.u r51.z, r51.z, r51.w
 46[421000d0_00ce00d0] add.u r52.x, r52.x, r51.z
 47[421000d0_00cc00d0] add.u r52.x, r52.x, r51.x
 48[46f000d1_201000d0] shr.b r52.y, r52.x, 16
 49[465000d1_00d12049] mull.u r52.y, 73, r52.y
 50[465000d0_204900d0] mull.u r52.x, r52.x, 73
 51[46d000d1_201000d1] shl.b r52.y, r52.y, 16
 52[421000d1_00d000d1] add.u r52.y, r52.y, r52.x
 53[46f002d2_20101008] (rpt2)shr.b r52.z, c2.x, 16
 54[46580ad5_00d200c9] (rpt2)mull.u r53.y, (r)r50.y, (r)r52.z
 55[46d000d8_201000d5] shl.b r54.x, r53.y, 16
 56[46d000da_201000d7] shl.b r54.z, r53.w, 16
 57[46d000d9_201000d6] shl.b r54.y, r53.z, 16
 58[202cc010_00000004] mov.u32u32 r4.x, c1.x
 59[202cc011_00000005] mov.u32u32 r4.y, c1.y
 60[4650000f_10080000] mull.u r3.w, r0.x, c2.x
 61[202cc012_00000000] mov.u32u32 r4.z, c0.x
 62[6181800f_000f0000] madsh.m16 r3.w, r0.x, r0.w, r3.w
 63[202cc013_00000001] mov.u32u32 r4.w, c0.y
 64[4210101f_204100d1] (ss)add.u r7.w, r52.y, 65
 65[42100020_204500d1] add.u r8.x, r52.y, 69
 66[200cc021_000000d1] mov.u32u32 r8.y, r52.y
 67[42100026_200100d1] add.u r9.z, r52.y, 1
 68[42100027_200500d1] add.u r9.w, r52.y, 5
 69[42100028_00d12009] add.u r10.x, 9, r52.y
 70[42100029_00d1200d] add.u r10.y, 13, r52.y
 71[c0060022_04c4003f] ldg.a.u32 r8.z, g[r4.x+(r7.w<<2)], 4
 72[4210002a_00d12011] add.u r10.z, 17, r52.y
 73[c0060036_04c40041] ldg.a.u32 r13.z, g[r4.x+(r8.x<<2)], 4
 74[4210002b_00d12015] add.u r10.w, 21, r52.y
 75[c006003a_01c40043] ldg.a.u32 r14.z, g[r4.x+(r8.y<<2)], 1
 76[4210002c_00d12019] add.u r11.x, 25, r52.y
 77[4210002d_00d1201d] add.u r11.y, 29, r52.y
 78[4210002e_00d12021] add.u r11.z, 33, r52.y
 79[4210002f_00d12025] add.u r11.w, 37, r52.y
 80[42100030_00d12029] add.u r12.x, 41, r52.y
 81[42100031_00d1202d] add.u r12.y, 45, r52.y
 82[42100032_00d12031] add.u r12.z, 49, r52.y
 83[42100033_00d12035] add.u r12.w, 53, r52.y
 84[42100034_00d12039] add.u r13.x, 57, r52.y
 85[42100035_00d1203d] add.u r13.y, 61, r52.y
 86[6180000f_000f1008] madsh.m16 r3.w, c2.x, r0.x, r3.w
 87[202cc014_00000002] mov.u32u32 r5.x, c0.z
 88[202cc015_00000003] mov.u32u32 r5.y, c0.w
 89[204cc017_03030303] mov.u32u32 r5.w, 0x3030303
 90[4218080f_00cc000f] (nop3) add.u r3.w, r3.w, r51.x
 91[46d80816_2005000f] (nop3) shl.b r5.z, r3.w, 5
 92[42100018_20040016] add.u r6.x, r5.z, 4
 93[42100019_20080016] add.u r6.y, r5.z, 8
 94[4210001a_200c0016] add.u r6.z, r5.z, 12
 95[4210001b_20100016] add.u r6.w, r5.z, 16
 96[4210001c_20140016] add.u r7.x, r5.z, 20
 97[4210001d_20180016] add.u r7.y, r5.z, 24
 98[4210001e_201c0016] add.u r7.z, r5.z, 28
 99[300cc0db_00000022] (sy)mov.u32u32 r54.w, r8.z
100[200cc0dc_00000023] mov.u32u32 r55.x, r8.w
101[200cc0dd_00000024] mov.u32u32 r55.y, r9.x
102[200cc0de_00000025] mov.u32u32 r55.z, r9.y
103[200cc0c2_00000036] mov.u32u32 r48.z, r13.z
104[200cc0c3_00000037] mov.u32u32 r48.w, r13.w
105[200cc0c4_00000038] mov.u32u32 r49.x, r14.x
106[200cc0c5_00000039] mov.u32u32 r49.y, r14.y
107[46d010cd_201000db] (ss)shl.b r51.y, r54.w, 16
108[471000d1_201000db] ashr.b r52.y, r54.w, 16
109[46d000ce_201000dc] shl.b r51.z, r55.x, 16
110[471000d2_201000dc] ashr.b r52.z, r55.x, 16
111[46d000cf_201000dd] shl.b r51.w, r55.y, 16
112[471000d3_201000dd] ashr.b r52.w, r55.y, 16
113[46d000d0_201000de] shl.b r52.x, r55.z, 16
114[471000d4_201000de] ashr.b r53.x, r55.z, 16
115[471000cd_201000cd] ashr.b r51.y, r51.y, 16
116[471000db_201000c2] ashr.b r54.w, r48.z, 16
117[471000ce_201000ce] ashr.b r51.z, r51.z, 16
118[471000dc_201000c3] ashr.b r55.x, r48.w, 16
119[471000cf_201000cf] ashr.b r51.w, r51.w, 16
120[471000dd_201000c4] ashr.b r55.y, r49.x, 16
121[471000d0_201000d0] ashr.b r52.x, r52.x, 16
122[421000cd_00d100cd] add.u r51.y, r51.y, r52.y
123[421000cd_00ce00cd] add.u r51.y, r51.y, r51.z
124[46d000d1_201000c2] shl.b r52.y, r48.z, 16
125[421000cd_00d200cd] add.u r51.y, r51.y, r52.z
126[471000ce_201000d1] ashr.b r51.z, r52.y, 16
127[421000cd_00cf00cd] add.u r51.y, r51.y, r51.w
128[46d000d2_201000c3] shl.b r52.z, r48.w, 16
129[421000cd_00d300cd] add.u r51.y, r51.y, r52.w
130[471000cf_201000d2] ashr.b r51.w, r52.z, 16
131[421000cd_00d000cd] add.u r51.y, r51.y, r52.x
132[46d000d3_201000c4] shl.b r52.w, r49.x, 16
133[465000d2_100800c9] mull.u r52.z, r50.y, c2.x
134[421000cd_00d400cd] add.u r51.y, r51.y, r53.x
135[471000d0_201000d3] ashr.b r52.x, r52.w, 16
136[421000d5_00d200d8] add.u r53.y, r54.x, r52.z
137[421000cd_00ce00cd] add.u r51.y, r51.y, r51.z
138[46d000d4_201000c5] shl.b r53.x, r49.y, 16
139[46f000d8_201000c9] shr.b r54.x, r50.y, 16
140[421000cd_00db00cd] add.u r51.y, r51.y, r54.w
141[471000d1_201000d4] ashr.b r52.y, r53.x, 16
142[421000cd_00cf00cd] add.u r51.y, r51.y, r51.w
143[465000db_00d81008] mull.u r54.w, c2.x, r54.x
144[465000d4_100800cb] mull.u r53.x, r50.w, c2.x
145[421000cd_00dc00cd] add.u r51.y, r51.y, r55.x
146[46d000c2_201000db] shl.b r48.z, r54.w, 16
147[421000d7_00d400da] add.u r53.w, r54.z, r53.x
148[421000cd_00d000cd] add.u r51.y, r51.y, r52.x
149[421000ce_00d500c2] add.u r51.z, r48.z, r53.y
150[46f000da_201000cb] shr.b r54.z, r50.w, 16
151[421000cd_00dd00cd] add.u r51.y, r51.y, r55.y
152[421000cd_00d100cd] add.u r51.y, r51.y, r52.y
153[465000dd_00da1008] mull.u r55.y, c2.x, r54.z
154[421000d1_00cc00ce] add.u r52.y, r51.z, r51.x
155[46d000c4_201000dd] shl.b r49.x, r55.y, 16
156[46f000d4_201000d1] shr.b r53.x, r52.y, 16
157[421000d0_00d700c4] add.u r52.x, r49.x, r53.w
158[465000da_00d42049] mull.u r54.z, 73, r53.x
159[465000d7_204900d1] mull.u r53.w, r52.y, 73
160[46d000dd_201000da] shl.b r55.y, r54.z, 16
161[421000c2_00d700dd] add.u r48.z, r55.y, r53.w
162[471000de_201000c5] ashr.b r55.z, r49.y, 16
163[465000d3_100800ca] mull.u r52.w, r50.z, c2.x
164[421000cd_00de00cd] add.u r51.y, r51.y, r55.z
165[421000d6_00d300d9] add.u r53.z, r54.y, r52.w
166[46f000d9_201000ca] shr.b r54.y, r50.z, 16
167[465000dc_00d91008] mull.u r55.x, c2.x, r54.y
168[46d000c3_201000dc] shl.b r48.w, r55.x, 16
169[421000cf_00d600c3] add.u r51.w, r48.w, r53.z
170[421000d2_00cc00cf] add.u r52.z, r51.w, r51.x
171[46f000d5_201000d2] shr.b r53.y, r52.z, 16
172[465000d8_204900d2] mull.u r54.x, r52.z, 73
173[465000db_00d52049] mull.u r54.w, 73, r53.y
174[46d000de_201000db] shl.b r55.z, r54.w, 16
175[421000c3_00d800de] add.u r48.w, r55.z, r54.x
176[421000d3_00cc00d0] add.u r52.w, r52.x, r51.x
177[46f000d6_201000d3] shr.b r53.z, r52.w, 16
178[465000d9_204900d3] mull.u r54.y, r52.w, 73
179[465000dc_00d62049] mull.u r55.x, 73, r53.z
180[46d000df_201000dc] shl.b r55.w, r55.x, 16
181[421000c4_00d900df] add.u r49.x, r55.w, r54.y
182[421000cc_200100cc] add.u r51.x, r51.x, 1
183[4210103b_204100c2] (ss)add.u r14.w, r48.z, 65
184[4210003c_204500c2] add.u r15.x, r48.z, 69
185[200cc03d_000000c2] mov.u32u32 r15.y, r48.z
186[4210003e_204100c3] add.u r15.z, r48.w, 65
187[4210003f_204500c3] add.u r15.w, r48.w, 69
188[200cc040_000000c3] mov.u32u32 r16.x, r48.w
189[42100041_204100c4] add.u r16.y, r49.x, 65
190[c0060042_04c40077] ldg.a.u32 r16.z, g[r4.x+(r14.w<<2)], 4
191[42100046_204500c4] add.u r17.z, r49.x, 69
192[c0060078_04c40079] ldg.a.u32 r30.x, g[r4.x+(r15.x<<2)], 4
193[200cc047_000000c4] mov.u32u32 r17.w, r49.x
194[c006007c_01c4007b] ldg.a.u32 r31.x, g[r4.x+(r15.y<<2)], 1
195[42100048_200100c2] add.u r18.x, r48.z, 1
196[c006001f_04c4007d] ldg.a.u32 r7.w, g[r4.x+(r15.z<<2)], 4
197[4210004b_200500c2] add.u r18.w, r48.z, 5
198[c0060036_04c4007f] ldg.a.u32 r13.z, g[r4.x+(r15.w<<2)], 4
199[4210004e_00c22009] add.u r19.z, 9, r48.z
200[00001000_00000000] (ss)nop
201[c006003b_01c40081] ldg.a.u32 r14.w, g[r4.x+(r16.x<<2)], 1
202[42100051_00c2200d] add.u r20.y, 13, r48.z
203[c006003c_04c40083] ldg.a.u32 r15.x, g[r4.x+(r16.y<<2)], 4
204[42100054_00c22011] add.u r21.x, 17, r48.z
205[42100057_00c22015] add.u r21.w, 21, r48.z
206[4210005a_00c22019] add.u r22.z, 25, r48.z
207[4210005d_00c2201d] add.u r23.y, 29, r48.z
208[42100060_00c22021] add.u r24.x, 33, r48.z
209[42100063_00c22025] add.u r24.w, 37, r48.z
210[42100066_00c22029] add.u r25.z, 41, r48.z
211[42100069_00c2202d] add.u r26.y, 45, r48.z
212[4210006c_00c22031] add.u r27.x, 49, r48.z
213[4210006f_00c22035] add.u r27.w, 53, r48.z
214[42100072_00c22039] add.u r28.z, 57, r48.z
215[42100075_00c2203d] add.u r29.y, 61, r48.z
216[42100049_200100c3] add.u r18.y, r48.w, 1
217[4210004c_200500c3] add.u r19.x, r48.w, 5
218[4210004f_00c32009] add.u r19.w, 9, r48.w
219[42100052_00c3200d] add.u r20.z, 13, r48.w
220[42100055_00c32011] add.u r21.y, 17, r48.w
221[42100058_00c32015] add.u r22.x, 21, r48.w
222[4210005b_00c32019] add.u r22.w, 25, r48.w
223[4210005e_00c3201d] add.u r23.z, 29, r48.w
224[42100061_00c32021] add.u r24.y, 33, r48.w
225[42100064_00c32025] add.u r25.x, 37, r48.w
226[42100067_00c32029] add.u r25.w, 41, r48.w
227[4210006a_00c3202d] add.u r26.z, 45, r48.w
228[4210006d_00c32031] add.u r27.y, 49, r48.w
229[42100070_00c32035] add.u r28.x, 53, r48.w
230[42100073_00c32039] add.u r28.w, 57, r48.w
231[42100076_00c3203d] add.u r29.z, 61, r48.w
232[4210004a_200100c4] add.u r18.z, r49.x, 1
233[4210004d_200500c4] add.u r19.y, r49.x, 5
234[42100050_00c42009] add.u r20.x, 9, r49.x
235[42100053_00c4200d] add.u r20.w, 13, r49.x
236[42100056_00c42011] add.u r21.z, 17, r49.x
237[42100059_00c42015] add.u r22.y, 21, r49.x
238[4210005c_00c42019] add.u r23.x, 25, r49.x
239[4210005f_00c4201d] add.u r23.w, 29, r49.x
240[42100062_00c42021] add.u r24.z, 33, r49.x
241[42100065_00c42025] add.u r25.y, 37, r49.x
242[42100068_00c42029] add.u r26.x, 41, r49.x
243[4210006b_00c4202d] add.u r26.w, 45, r49.x
244[4210006e_00c42031] add.u r27.z, 49, r49.x
245[42100071_00c42035] add.u r28.y, 53, r49.x
246[42100074_00c42039] add.u r29.x, 57, r49.x
247[42100077_00c4203d] add.u r29.w, 61, r49.x
248[300cc0ce_00000042] (sy)mov.u32u32 r51.z, r16.z
249[200cc0cf_00000043] mov.u32u32 r51.w, r16.w
250[200cc0d0_00000044] mov.u32u32 r52.x, r17.x
251[200cc0d1_00000045] mov.u32u32 r52.y, r17.y
252[200cc0d2_00000078] mov.u32u32 r52.z, r30.x
253[200cc0d3_00000079] mov.u32u32 r52.w, r30.y
254[200cc0d4_0000007a] mov.u32u32 r53.x, r30.z
255[200cc0d5_0000007b] mov.u32u32 r53.y, r30.w
256[200cc0d6_0000001f] mov.u32u32 r53.z, r7.w
257[200cc0d7_00000020] mov.u32u32 r53.w, r8.x
258[200cc0d8_00000021] mov.u32u32 r54.x, r8.y
259[200cc0d9_00000022] mov.u32u32 r54.y, r8.z
260[200cc0da_00000036] mov.u32u32 r54.z, r13.z
261[200cc0db_00000037] mov.u32u32 r54.w, r13.w
262[200cc0dc_00000038] mov.u32u32 r55.x, r14.x
263[200cc0dd_00000039] mov.u32u32 r55.y, r14.y
264[200cc0c5_0000003f] mov.u32u32 r49.y, r15.w
265[200cc0c2_0000003c] mov.u32u32 r48.z, r15.x
266[200cc0c3_0000003d] mov.u32u32 r48.w, r15.y
267[200cc0c4_0000003e] mov.u32u32 r49.x, r15.z
268[00001000_00000000] (ss)nop
269[c0060040_04c4008d] ldg.a.u32 r16.x, g[r4.x+(r17.z<<2)], 4
270[c0060044_01c4008f] ldg.a.u32 r17.x, g[r4.x+(r17.w<<2)], 1
271[00001000_00000000] (ss)nop
272[c0060045_02c4901f] ldg.a.u32 r17.y, g[r4.z+(r3.w<<3)], 2
273[c0060078_04c5002d] ldg.a.u32 r30.x, g[r5.x+(r5.z<<2)], 4
274[c006001f_04c50031] ldg.a.u32 r7.w, g[r5.x+(r6.x<<2)], 4
275[c0060023_04c4004d] ldg.a.u32 r8.w, g[r4.x+(r9.z<<2)], 4
276[c0060036_04c40091] ldg.a.u32 r13.z, g[r4.x+(r18.x<<2)], 4
277[46d01016_201000ce] (ss)shl.b r5.z, r51.z, 16
278[471808ce_201000ce] (nop3) ashr.b r51.z, r51.z, 16
279[47100016_20100016] ashr.b r5.z, r5.z, 16
280[300cc0de_00000040] (sy)mov.u32u32 r55.z, r16.x
281[200cc0df_00000041] mov.u32u32 r55.w, r16.y
282[200cc0c0_00000042] mov.u32u32 r48.x, r16.z
283[200cc0c1_00000043] mov.u32u32 r48.y, r16.w
284[4070097d_003a0045] (rpt1)mul.f r31.y, (r)r17.y, r14.z
285[40700912_003b0045] (rpt1)mul.f r4.z, (r)r17.y, r14.w
286[c006003a_04c40093] ldg.a.u32 r14.z, g[r4.x+(r18.y<<2)], 4
287[43900047_10200078] and.b r17.w, r30.x, c8.x
288[00001000_00000000] (ss)nop
289[c006003e_04c40095] ldg.a.u32 r15.z, g[r4.x+(r18.z<<2)], 4
290[42100016_00ce0016] add.u r5.z, r5.z, r51.z
291[46d000ce_201000cf] shl.b r51.z, r51.w, 16
292[471000ce_201000ce] ashr.b r51.z, r51.z, 16
293[471000cf_201000cf] ashr.b r51.w, r51.w, 16
294[40700901_007c0045] (rpt1)mul.f r0.y, (r)r17.y, r31.x
295[66a3800f_00046023] dp2acc.mixed.low r3.w, r8.w, r17.w, r1.x
296[643c047c_00173002] shrm r31.x, 2, r30.x, r5.w
297[643c047f_00173004] shrm r31.w, 4, r30.x, r5.w
298[40700045_00440045] mul.f r17.y, r17.y, r17.x
299[42101016_00ce0016] (ss)add.u r5.z, r5.z, r51.z
300[40700046_00440046] mul.f r17.z, r17.z, r17.x
301[643c0c78_00173006] (nop1) shrm r30.x, 6, r30.x, r5.w
302[200cc0ce_00000016] mov.u32u32 r51.z, r5.z
303[200cd016_00000023] (ss)mov.u32u32 r5.z, r8.w
304[421000ce_00cf00ce] add.u r51.z, r51.z, r51.w
305[46d000cf_201000d0] shl.b r51.w, r52.x, 16
306[471000cf_201000cf] ashr.b r51.w, r51.w, 16
307[471000d0_201000d0] ashr.b r52.x, r52.x, 16
308[421000ce_00cf00ce] add.u r51.z, r51.z, r51.w
309[421000ce_00d000ce] add.u r51.z, r51.z, r52.x
310[46d000cf_201000d2] shl.b r51.w, r52.z, 16
311[46d000d0_201000d1] shl.b r52.x, r52.y, 16
312[471000cf_201000cf] ashr.b r51.w, r51.w, 16
313[471000d2_201000d2] ashr.b r52.z, r52.z, 16
314[471000d0_201000d0] ashr.b r52.x, r52.x, 16
315[471000d1_201000d1] ashr.b r52.y, r52.y, 16
316[421000ce_00d000ce] add.u r51.z, r51.z, r52.x
317[421000ce_00d100ce] add.u r51.z, r51.z, r52.y
318[46d000d0_201000d3] shl.b r52.x, r52.w, 16
319[421000ce_00cf00ce] add.u r51.z, r51.z, r51.w
320[46d000d1_201000d4] shl.b r52.y, r53.x, 16
321[471000d0_201000d0] ashr.b r52.x, r52.x, 16
322[471000d3_201000d3] ashr.b r52.w, r52.w, 16
323[421000ce_00d200ce] add.u r51.z, r51.z, r52.z
324[471000d1_201000d1] ashr.b r52.y, r52.y, 16
325[471000d4_201000d4] ashr.b r53.x, r53.x, 16
326[421000ce_00d000ce] add.u r51.z, r51.z, r52.x
327[46d000d2_201000d5] shl.b r52.z, r53.y, 16
328[421000ce_00d300ce] add.u r51.z, r51.z, r52.w
329[471000d2_201000d2] ashr.b r52.z, r52.z, 16
330[471000d5_201000d5] ashr.b r53.y, r53.y, 16
331[421000ce_00d100ce] add.u r51.z, r51.z, r52.y
332[421000ce_00d400ce] add.u r51.z, r51.z, r53.x
333[421000ce_00d200ce] add.u r51.z, r51.z, r52.z
334[421000ce_00d500ce] add.u r51.z, r51.z, r53.y
335[46d000d0_201000d6] shl.b r52.x, r53.z, 16
336[471000d1_201000d6] ashr.b r52.y, r53.z, 16
337[471000d4_201000d7] ashr.b r53.x, r53.w, 16
338[46d000d5_201000d8] shl.b r53.y, r54.x, 16
339[471000d2_201000d0] ashr.b r52.z, r52.x, 16
340[46d000d6_201000d9] shl.b r53.z, r54.y, 16
341[471000d8_201000d8] ashr.b r54.x, r54.x, 16
342[421000d2_00d100d2] add.u r52.z, r52.z, r52.y
343[471000d9_201000d9] ashr.b r54.y, r54.y, 16
344[46d000d1_201000d7] shl.b r52.y, r53.w, 16
345[471000d3_201000d1] ashr.b r52.w, r52.y, 16
346[471000d7_201000da] ashr.b r53.w, r54.z, 16
347[421000d2_00d300d2] add.u r52.z, r52.z, r52.w
348[421000d2_00d400d2] add.u r52.z, r52.z, r53.x
349[46d000d3_201000da] shl.b r52.w, r54.z, 16
350[471000d4_201000d5] ashr.b r53.x, r53.y, 16
351[471000d3_201000d3] ashr.b r52.w, r52.w, 16
352[471000da_201000dd] ashr.b r54.z, r55.y, 16
353[421000d2_00d400d2] add.u r52.z, r52.z, r53.x
354[471000d5_201000d6] ashr.b r53.y, r53.z, 16
355[421000d2_00d800d2] add.u r52.z, r52.z, r54.x
356[46d000d4_201000db] shl.b r53.x, r54.w, 16
357[46d000d6_201000dd] shl.b r53.z, r55.y, 16
358[421000d2_00d500d2] add.u r52.z, r52.z, r53.y
359[471000d8_201000db] ashr.b r54.x, r54.w, 16
360[471000d4_201000d4] ashr.b r53.x, r53.x, 16
361[471000d6_201000d6] ashr.b r53.z, r53.z, 16
362[421000d2_00d900d2] add.u r52.z, r52.z, r54.y
363[46d000d5_201000dc] shl.b r53.y, r55.x, 16
364[421000d2_00d300d2] add.u r52.z, r52.z, r52.w
365[471000d9_201000dc] ashr.b r54.y, r55.x, 16
366[471000d5_201000d5] ashr.b r53.y, r53.y, 16
367[421000d2_00d700d2] add.u r52.z, r52.z, r53.w
368[421000d2_00d400d2] add.u r52.z, r52.z, r53.x
369[421000d2_00d800d2] add.u r52.z, r52.z, r54.x
370[421000d2_00d500d2] add.u r52.z, r52.z, r53.y
371[421000d2_00d900d2] add.u r52.z, r52.z, r54.y
372[421000d2_00d600d2] add.u r52.z, r52.z, r53.z
373[421000d2_00da00d2] add.u r52.z, r52.z, r54.z
374[471000d3_201000c2] ashr.b r52.w, r48.z, 16
375[46d000d7_201000c2] shl.b r53.w, r48.z, 16
376[471000d4_201000c3] ashr.b r53.x, r48.w, 16
377[46d000d8_201000c3] shl.b r54.x, r48.w, 16
378[471000d5_201000c4] ashr.b r53.y, r49.x, 16
379[46d000d9_201000c4] shl.b r54.y, r49.x, 16
380[471000d6_201000c5] ashr.b r53.z, r49.y, 16
381[46d000da_201000c5] shl.b r54.z, r49.y, 16
382[471000d7_201000d7] ashr.b r53.w, r53.w, 16
383[46d000c2_201000de] shl.b r48.z, r55.z, 16
384[471000d8_201000d8] ashr.b r54.x, r54.x, 16
385[46d000c3_201000df] shl.b r48.w, r55.w, 16
386[471000d9_201000d9] ashr.b r54.y, r54.y, 16
387[46d000c4_201000c0] shl.b r49.x, r48.x, 16
388[471000da_201000da] ashr.b r54.z, r54.z, 16
389[46d000c5_201000c1] shl.b r49.y, r48.y, 16
390[421000d7_00d300d7] add.u r53.w, r53.w, r52.w
391[471000db_201000c5] ashr.b r54.w, r49.y, 16
392[421000d7_00d800d7] add.u r53.w, r53.w, r54.x
393[471000d3_201000de] ashr.b r52.w, r55.z, 16
394[421000d7_00d400d7] add.u r53.w, r53.w, r53.x
395[471000d8_201000c2] ashr.b r54.x, r48.z, 16
396[421000d7_00d900d7] add.u r53.w, r53.w, r54.y
397[471000d4_201000df] ashr.b r53.x, r55.w, 16
398[421000d7_00d500d7] add.u r53.w, r53.w, r53.y
399[471000d9_201000c3] ashr.b r54.y, r48.w, 16
400[421000d7_00da00d7] add.u r53.w, r53.w, r54.z
401[471000d5_201000c0] ashr.b r53.y, r48.x, 16
402[421000d7_00d600d7] add.u r53.w, r53.w, r53.z
403[471000da_201000c4] ashr.b r54.z, r49.x, 16
404[421000d7_00d800d7] add.u r53.w, r53.w, r54.x
405[471000d6_201000c1] ashr.b r53.z, r48.y, 16
406[421000d7_00d300d7] add.u r53.w, r53.w, r52.w
407[421000d7_00d900d7] add.u r53.w, r53.w, r54.y
408[421000d7_00d400d7] add.u r53.w, r53.w, r53.x
409[421000d7_00da00d7] add.u r53.w, r53.w, r54.z
410[421000d7_00d500d7] add.u r53.w, r53.w, r53.y
411[421000d7_00db00d7] add.u r53.w, r53.w, r54.w
412[421000d7_00d600d7] add.u r53.w, r53.w, r53.z
413[76a38018_0004603a] (sy)dp2acc.mixed.low r6.x, r14.z, r17.w, r1.x
414[66a38842_0004603e] (nop1) dp2acc.mixed.low r16.z, r15.z, r17.w, r1.x
415[66a3800f_400f6016] dp2acc.mixed.high r3.w, r5.z, r17.w, r3.w
416[200cc016_00000025] mov.u32u32 r5.z, r9.y
417[66a38818_4018603a] (nop1) dp2acc.mixed.high r6.x, r14.z, r17.w, r6.x
418[66be000f_000f6024] dp2acc.mixed.low r3.w, r9.x, r31.x, r3.w
419[200cd0c1_00000005] (ss)mov.u32u32 r48.y, r1.y
420[66be0818_0018603b] (nop1) dp2acc.mixed.low r6.x, r14.w, r31.x, r6.x
421[66be080f_400f6024] (nop1) dp2acc.mixed.high r3.w, r9.x, r31.x, r3.w
422[66be0818_4018603b] (nop1) dp2acc.mixed.high r6.x, r14.w, r31.x, r6.x
423[66bf800f_000f6016] dp2acc.mixed.low r3.w, r5.z, r31.w, r3.w
424[200cc016_00000025] mov.u32u32 r5.z, r9.y
425[66bf8018_0018e03c] (nop2) dp2acc.mixed.low r6.x, r15.x, r31.w, r6.x
426[66bf800f_400f6016] dp2acc.mixed.high r3.w, r5.z, r31.w, r3.w
427[66a38016_00046036] dp2acc.mixed.low r5.z, r13.z, r17.w, r1.x
428[66bf8818_4018603c] (nop1) dp2acc.mixed.high r6.x, r15.x, r31.w, r6.x
429[66bc000f_000f6026] dp2acc.mixed.low r3.w, r9.z, r30.x, r3.w
430[66a38016_40166036] dp2acc.mixed.high r5.z, r13.z, r17.w, r5.z
431[66a38047_4042603e] dp2acc.mixed.high r17.w, r15.z, r17.w, r16.z
432[66bc0018_0018603d] dp2acc.mixed.low r6.x, r15.y, r30.x, r6.x
433[66bc000f_400f6026] dp2acc.mixed.high r3.w, r9.z, r30.x, r3.w
434[66be0016_00166037] dp2acc.mixed.low r5.z, r13.w, r31.x, r5.z
435[66be0047_0047603f] dp2acc.mixed.low r17.w, r15.w, r31.x, r17.w
436[66bc0818_4018603d] (nop1) dp2acc.mixed.high r6.x, r15.y, r30.x, r6.x
437[66be0016_40166037] dp2acc.mixed.high r5.z, r13.w, r31.x, r5.z
438[66be007c_4047603f] dp2acc.mixed.high r31.x, r15.w, r31.x, r17.w
439[43900847_1020001f] (nop1) and.b r17.w, r7.w, c8.x
440[66bf8016_00166038] dp2acc.mixed.low r5.z, r14.x, r31.w, r5.z
441[66bf807c_007c6040] dp2acc.mixed.low r31.x, r16.x, r31.w, r31.x
442[66a38042_00046023] dp2acc.mixed.low r16.z, r8.w, r17.w, r1.x
443[66a38043_00046036] dp2acc.mixed.low r16.w, r13.z, r17.w, r1.x
444[66a38044_0004603a] dp2acc.mixed.low r17.x, r14.z, r17.w, r1.x
445[66a38048_0004603e] dp2acc.mixed.low r18.x, r15.z, r17.w, r1.x
446[66a38023_40426023] dp2acc.mixed.high r8.w, r8.w, r17.w, r16.z
447[66a38036_40436036] dp2acc.mixed.high r13.z, r13.z, r17.w, r16.w
448[66a3803a_4044603a] dp2acc.mixed.high r14.z, r14.z, r17.w, r17.x
449[66a3803e_4048603e] dp2acc.mixed.high r15.z, r15.z, r17.w, r18.x
450[c0060047_04c4004f] ldg.a.u32 r17.w, g[r4.x+(r9.w<<2)], 4
451[66bf8016_40166038] dp2acc.mixed.high r5.z, r14.x, r31.w, r5.z
452[66bf807f_407c6040] dp2acc.mixed.high r31.w, r16.x, r31.w, r31.x
453[640f847c_00173002] shrm r31.x, 2, r7.w, r5.w
454[64110443_00173004] shrm r16.w, 4, r8.z, r5.w
455[66bc0016_00166039] dp2acc.mixed.low r5.z, r14.y, r30.x, r5.z
456[66bc007f_007f6041] dp2acc.mixed.low r31.w, r16.y, r30.x, r31.w
457[66be0023_00236024] dp2acc.mixed.low r8.w, r9.x, r31.x, r8.w
458[66be0036_00366037] dp2acc.mixed.low r13.z, r13.w, r31.x, r13.z
459[66bc0016_40166039] dp2acc.mixed.high r5.z, r14.y, r30.x, r5.z
460[66bc0078_407f6041] dp2acc.mixed.high r30.x, r16.y, r30.x, r31.w
461[66be0024_40236024] dp2acc.mixed.high r9.x, r9.x, r31.x, r8.w
462[640f847f_00173004] shrm r31.w, 4, r7.w, r5.w
463[640f841f_00173006] shrm r7.w, 6, r7.w, r5.w
464[66be003a_003a603b] dp2acc.mixed.low r14.z, r14.w, r31.x, r14.z
465[66be003e_003e603f] dp2acc.mixed.low r15.z, r15.w, r31.x, r15.z
466[66bf8024_00246025] dp2acc.mixed.low r9.x, r9.y, r31.w, r9.x
467[66be0037_40366037] dp2acc.mixed.high r13.w, r13.w, r31.x, r13.z
468[43900023_10200020] and.b r8.w, r8.x, c8.x
469[66be003b_403a603b] dp2acc.mixed.high r14.w, r14.w, r31.x, r14.z
470[66bf8025_40246025] dp2acc.mixed.high r9.y, r9.y, r31.w, r9.x
471[66be003f_403e603f] dp2acc.mixed.high r15.w, r15.w, r31.x, r15.z
472[4390007c_10200079] and.b r31.x, r30.y, c8.x
473[66bf8037_00376038] dp2acc.mixed.low r13.w, r14.x, r31.w, r13.w
474[668f8025_00256026] dp2acc.mixed.low r9.y, r9.z, r7.w, r9.y
475[66bf803b_003b603c] dp2acc.mixed.low r14.w, r15.x, r31.w, r14.w
476[66bf803f_003f6040] dp2acc.mixed.low r15.w, r16.x, r31.w, r15.w
477[64100424_00173002] shrm r9.x, 2, r8.x, r5.w
478[668f8026_40256026] dp2acc.mixed.high r9.z, r9.z, r7.w, r9.y
479[66bf8038_40376038] dp2acc.mixed.high r14.x, r14.x, r31.w, r13.w
480[66bf803c_403b603c] dp2acc.mixed.high r15.x, r15.x, r31.w, r14.w
481[66bf8040_403f6040] dp2acc.mixed.high r16.x, r16.x, r31.w, r15.w
482[643c847f_00173002] shrm r31.w, 2, r30.y, r5.w
483[668f8038_00386039] dp2acc.mixed.low r14.x, r14.y, r7.w, r14.x
484[668f803c_003c603d] dp2acc.mixed.low r15.x, r15.y, r7.w, r15.x
485[668f8040_00406041] dp2acc.mixed.low r16.x, r16.y, r7.w, r16.x
486[64100425_00173004] shrm r9.y, 4, r8.x, r5.w
487[668f8039_40386039] dp2acc.mixed.high r14.y, r14.y, r7.w, r14.x
488[668f803d_403c603d] dp2acc.mixed.high r15.y, r15.y, r7.w, r15.x
489[668f8041_40406041] dp2acc.mixed.high r16.y, r16.y, r7.w, r16.x
490[643c841f_00173004] shrm r7.w, 4, r30.y, r5.w
491[64100420_00173006] shrm r8.x, 6, r8.x, r5.w
492[643c8479_00173006] shrm r30.y, 6, r30.y, r5.w
493[64110442_00173002] shrm r16.z, 2, r8.z, r5.w
494[43900040_10200022] and.b r16.x, r8.z, c8.x
495[64110422_00173006] shrm r8.z, 6, r8.z, r5.w
496[43901027_1020007a] (ss)and.b r9.w, r30.z, c8.x
497[43900038_10200021] and.b r14.x, r8.y, c8.x
498[643d0436_00173002] shrm r13.z, 2, r30.z, r5.w
499[6410843a_00173002] shrm r14.z, 2, r8.y, r5.w
500[643d0437_00173004] shrm r13.w, 4, r30.z, r5.w
501[6410843b_00173004] shrm r14.w, 4, r8.y, r5.w
502[643d047a_00173006] shrm r30.z, 6, r30.z, r5.w
503[64108421_00173006] shrm r8.y, 6, r8.y, r5.w
504[4390003c_1020007b] and.b r15.x, r30.w, c8.x
505[643d843e_00173002] shrm r15.z, 2, r30.w, r5.w
506[643d843f_00173004] shrm r15.w, 4, r30.w, r5.w
507[643d847b_00173006] shrm r30.w, 6, r30.w, r5.w
508[76be000f_000f6047] (sy)dp2acc.mixed.low r3.w, r17.w, r31.x, r3.w
509[66918026_0026e047] (nop2) dp2acc.mixed.low r9.z, r17.w, r8.w, r9.z
510[66be000f_400f6047] dp2acc.mixed.high r3.w, r17.w, r31.x, r3.w
511[66918047_40266047] dp2acc.mixed.high r17.w, r17.w, r8.w, r9.z
512[200cc026_00000049] mov.u32u32 r9.z, r18.y
513[00000000_00000000] nop
514[66bf800f_000f6048] dp2acc.mixed.low r3.w, r18.x, r31.w, r3.w
515[66920047_0047e048] (nop2) dp2acc.mixed.low r17.w, r18.x, r9.x, r17.w
516[66bf800f_400f6048] dp2acc.mixed.high r3.w, r18.x, r31.w, r3.w
517[66920048_4047e048] (nop2) dp2acc.mixed.high r18.x, r18.x, r9.x, r17.w
518[668f800f_000f6026] dp2acc.mixed.low r3.w, r9.z, r7.w, r3.w
519[66928048_00486049] dp2acc.mixed.low r18.x, r18.y, r9.y, r18.x
520[200cc026_00000049] mov.u32u32 r9.z, r18.y
521[00000100_00000000] (rpt1)nop
522[66928049_40486049] dp2acc.mixed.high r18.y, r18.y, r9.y, r18.x
523[668f800f_400f6026] dp2acc.mixed.high r3.w, r9.z, r7.w, r3.w
524[200cc026_00000046] mov.u32u32 r9.z, r17.z
525[00000000_00000000] nop
526[66900049_0049604a] dp2acc.mixed.low r18.y, r18.z, r8.x, r18.y
527[66bc880f_000fe04a] (nop3) dp2acc.mixed.low r3.w, r18.z, r30.y, r3.w
528[66bc800f_400f604a] dp2acc.mixed.high r3.w, r18.z, r30.y, r3.w
529[6690004a_4049604a] dp2acc.mixed.high r18.z, r18.z, r8.x, r18.y
530[c0060046_04c40097] ldg.a.u32 r17.z, g[r4.x+(r18.w<<2)], 4
531[300cc04b_00000046] (sy)mov.u32u32 r18.w, r17.z
532[66918039_0039e046] (nop2) dp2acc.mixed.low r14.y, r17.z, r8.w, r14.y
533[66be0016_0016604b] dp2acc.mixed.low r5.z, r18.w, r31.x, r5.z
534[200cc04b_00000046] mov.u32u32 r18.w, r17.z
535[66918046_40396046] dp2acc.mixed.high r17.z, r17.z, r8.w, r14.y
536[200cc039_00000045] mov.u32u32 r14.y, r17.y
537[00000000_00000000] nop
538[66be0016_4016604b] dp2acc.mixed.high r5.z, r18.w, r31.x, r5.z
539[66920046_0046e047] (nop2) dp2acc.mixed.low r17.z, r17.w, r9.x, r17.z
540[66bf8816_0016e047] (nop3) dp2acc.mixed.low r5.z, r17.w, r31.w, r5.z
541[66bf8016_40166047] dp2acc.mixed.high r5.z, r17.w, r31.w, r5.z
542[66920047_4046e047] (nop2) dp2acc.mixed.high r17.w, r17.w, r9.x, r17.z
543[668f8016_00166048] dp2acc.mixed.low r5.z, r18.x, r7.w, r5.z
544[66928047_0047e048] (nop2) dp2acc.mixed.low r17.w, r18.x, r9.y, r17.w
545[668f8016_40166048] dp2acc.mixed.high r5.z, r18.x, r7.w, r5.z
546[66928048_40476048] dp2acc.mixed.high r18.x, r18.x, r9.y, r17.w
547[c0060044_04c40099] ldg.a.u32 r17.x, g[r4.x+(r19.x<<2)], 4
548[00000100_00000000] (rpt1)nop
549[66bc8016_00166049] dp2acc.mixed.low r5.z, r18.y, r30.y, r5.z
550[66900048_0048e049] (nop2) dp2acc.mixed.low r18.x, r18.y, r8.x, r18.x
551[66bc8016_40166049] dp2acc.mixed.high r5.z, r18.y, r30.y, r5.z
552[66900049_40486049] dp2acc.mixed.high r18.y, r18.y, r8.x, r18.x
553[300cc04b_00000044] (sy)mov.u32u32 r18.w, r17.x
554[6691803d_003de044] (nop2) dp2acc.mixed.low r15.y, r17.x, r8.w, r15.y
555[66be0018_0018604b] dp2acc.mixed.low r6.x, r18.w, r31.x, r6.x
556[200cc04b_00000044] mov.u32u32 r18.w, r17.x
557[66918044_403d6044] dp2acc.mixed.high r17.x, r17.x, r8.w, r15.y
558[200cc03d_00000043] mov.u32u32 r15.y, r16.w
559[00000000_00000000] nop
560[66be0018_4018604b] dp2acc.mixed.high r6.x, r18.w, r31.x, r6.x
561[66920044_0044e045] (nop2) dp2acc.mixed.low r17.x, r17.y, r9.x, r17.x
562[66bf8818_0018e045] (nop3) dp2acc.mixed.low r6.x, r17.y, r31.w, r6.x
563[66bf8018_40186045] dp2acc.mixed.high r6.x, r17.y, r31.w, r6.x
564[66920045_4044e045] (nop2) dp2acc.mixed.high r17.y, r17.y, r9.x, r17.x
565[668f8018_00186046] dp2acc.mixed.low r6.x, r17.z, r7.w, r6.x
566[66928045_0045e046] (nop2) dp2acc.mixed.low r17.y, r17.z, r9.y, r17.y
567[668f8018_40186046] dp2acc.mixed.high r6.x, r17.z, r7.w, r6.x
568[66928046_4045e046] (nop2) dp2acc.mixed.high r17.z, r17.z, r9.y, r17.y
569[66bc8018_00186047] dp2acc.mixed.low r6.x, r17.w, r30.y, r6.x
570[66900046_0046e047] (nop2) dp2acc.mixed.low r17.z, r17.w, r8.x, r17.z
571[66bc8018_40186047] dp2acc.mixed.high r6.x, r17.w, r30.y, r6.x
572[66900047_40466047] dp2acc.mixed.high r17.w, r17.w, r8.x, r17.z
573[c0060043_04c4009b] ldg.a.u32 r16.w, g[r4.x+(r19.y<<2)], 4
574[300cc048_00000043] (sy)mov.u32u32 r18.x, r16.w
575[66be0078_0078e043] (nop2) dp2acc.mixed.low r30.x, r16.w, r31.x, r30.x
576[66918041_00416048] dp2acc.mixed.low r16.y, r18.x, r8.w, r16.y
577[200cc048_00000043] mov.u32u32 r18.x, r16.w
578[66be007c_4078e043] (nop2) dp2acc.mixed.high r31.x, r16.w, r31.x, r30.x
579[66918043_40416048] dp2acc.mixed.high r16.w, r18.x, r8.w, r16.y
580[66bf807c_007ce044] (nop2) dp2acc.mixed.low r31.x, r17.x, r31.w, r31.x
581[66920043_00436044] dp2acc.mixed.low r16.w, r17.x, r9.x, r16.w
582[66bf807f_407ce044] (nop2) dp2acc.mixed.high r31.w, r17.x, r31.w, r31.x
583[66920044_40436044] dp2acc.mixed.high r17.x, r17.x, r9.x, r16.w
584[200cc024_00000045] mov.u32u32 r9.x, r17.y
585[00000100_00000000] (rpt1)nop
586[66928044_00446045] dp2acc.mixed.low r17.x, r17.y, r9.y, r17.x
587[668f807f_007f6024] dp2acc.mixed.low r31.w, r9.x, r7.w, r31.w
588[200cc024_00000045] mov.u32u32 r9.x, r17.y
589[00000000_00000000] nop
590[66928845_40446045] (nop1) dp2acc.mixed.high r17.y, r17.y, r9.y, r17.x
591[668f881f_407f6024] (nop1) dp2acc.mixed.high r7.w, r9.x, r7.w, r31.w
592[66900845_00456046] (nop1) dp2acc.mixed.low r17.y, r17.z, r8.x, r17.y
593[66bc881f_001fe046] (nop3) dp2acc.mixed.low r7.w, r17.z, r30.y, r7.w
594[66bc8079_401f6046] dp2acc.mixed.high r30.y, r17.z, r30.y, r7.w
595[200cc01f_00000022] mov.u32u32 r7.w, r8.z
596[c0060022_04c40051] ldg.a.u32 r8.z, g[r4.x+(r10.x<<2)], 4
597[66900046_40456046] dp2acc.mixed.high r17.z, r17.z, r8.x, r17.y
598[300cc041_00000022] (sy)mov.u32u32 r16.y, r8.z
599[6693800f_000fe022] (nop2) dp2acc.mixed.low r3.w, r8.z, r9.w, r3.w
600[669c004a_004a6041] dp2acc.mixed.low r18.z, r16.y, r14.x, r18.z
601[200cc041_00000022] mov.u32u32 r16.y, r8.z
602[6693800f_400fe022] (nop2) dp2acc.mixed.high r3.w, r8.z, r9.w, r3.w
603[669c0022_404a6041] dp2acc.mixed.high r8.z, r16.y, r14.x, r18.z
604[c006004a_04c4009d] ldg.a.u32 r18.z, g[r4.x+(r19.z<<2)], 4
605[669b000f_000fe023] (nop2) dp2acc.mixed.low r3.w, r8.w, r13.z, r3.w
606[669d0022_00226023] dp2acc.mixed.low r8.z, r8.w, r14.z, r8.z
607[669b000f_400fe023] (nop2) dp2acc.mixed.high r3.w, r8.w, r13.z, r3.w
608[669d0023_40226023] dp2acc.mixed.high r8.w, r8.w, r14.z, r8.z
609[669b800f_000fe024] (nop2) dp2acc.mixed.low r3.w, r9.x, r13.w, r3.w
610[669d8023_00236024] dp2acc.mixed.low r8.w, r9.x, r14.w, r8.w
611[669b800f_400fe024] (nop2) dp2acc.mixed.high r3.w, r9.x, r13.w, r3.w
612[669d8024_40236024] dp2acc.mixed.high r9.x, r9.x, r14.w, r8.w
613[66bd000f_000fe025] (nop2) dp2acc.mixed.low r3.w, r9.y, r30.z, r3.w
614[66908024_00246025] dp2acc.mixed.low r9.x, r9.y, r8.y, r9.x
615[66bd000f_400fe025] (nop2) dp2acc.mixed.high r3.w, r9.y, r30.z, r3.w
616[66908025_40246025] dp2acc.mixed.high r9.y, r9.y, r8.y, r9.x
617[76938016_0016604a] (sy)dp2acc.mixed.low r5.z, r18.z, r9.w, r5.z
618[669c0049_0049e04a] (nop2) dp2acc.mixed.low r18.y, r18.z, r14.x, r18.y
619[66938016_4016604a] dp2acc.mixed.high r5.z, r18.z, r9.w, r5.z
620[669c004a_4049e04a] (nop2) dp2acc.mixed.high r18.z, r18.z, r14.x, r18.y
621[669b0016_0016604b] dp2acc.mixed.low r5.z, r18.w, r13.z, r5.z
622[669d004a_004ae04b] (nop2) dp2acc.mixed.low r18.z, r18.w, r14.z, r18.z
623[669b0016_4016604b] dp2acc.mixed.high r5.z, r18.w, r13.z, r5.z
624[669d004b_404ae04b] (nop2) dp2acc.mixed.high r18.w, r18.w, r14.z, r18.z
625[669b8016_0016604c] dp2acc.mixed.low r5.z, r19.x, r13.w, r5.z
626[669d804b_004be04c] (nop2) dp2acc.mixed.low r18.w, r19.x, r14.w, r18.w
627[669b8016_4016604c] dp2acc.mixed.high r5.z, r19.x, r13.w, r5.z
628[669d804c_404b604c] dp2acc.mixed.high r19.x, r19.x, r14.w, r18.w
629[c0060048_04c4009f] ldg.a.u32 r18.x, g[r4.x+(r19.w<<2)], 4
630[00000100_00000000] (rpt1)nop
631[66bd0016_0016604d] dp2acc.mixed.low r5.z, r19.y, r30.z, r5.z
632[6690804c_004ce04d] (nop2) dp2acc.mixed.low r19.x, r19.y, r8.y, r19.x
633[66bd0016_4016604d] dp2acc.mixed.high r5.z, r19.y, r30.z, r5.z
634[6690804d_404c604d] dp2acc.mixed.high r19.y, r19.y, r8.y, r19.x
635[76938018_00186048] (sy)dp2acc.mixed.low r6.x, r18.x, r9.w, r6.x
636[669c0047_0047e048] (nop2) dp2acc.mixed.low r17.w, r18.x, r14.x, r17.w
637[66938018_40186048] dp2acc.mixed.high r6.x, r18.x, r9.w, r6.x
638[669c0048_4047e048] (nop2) dp2acc.mixed.high r18.x, r18.x, r14.x, r17.w
639[669b0018_00186049] dp2acc.mixed.low r6.x, r18.y, r13.z, r6.x
640[669d0048_0048e049] (nop2) dp2acc.mixed.low r18.x, r18.y, r14.z, r18.x
641[669b0018_40186049] dp2acc.mixed.high r6.x, r18.y, r13.z, r6.x
642[669d0049_4048e049] (nop2) dp2acc.mixed.high r18.y, r18.y, r14.z, r18.x
643[669b8018_0018604a] dp2acc.mixed.low r6.x, r18.z, r13.w, r6.x
644[669d8049_0049e04a] (nop2) dp2acc.mixed.low r18.y, r18.z, r14.w, r18.y
645[669b8018_4018604a] dp2acc.mixed.high r6.x, r18.z, r13.w, r6.x
646[669d804a_4049e04a] (nop2) dp2acc.mixed.high r18.z, r18.z, r14.w, r18.y
647[66bd0018_0018604b] dp2acc.mixed.low r6.x, r18.w, r30.z, r6.x
648[6690804a_004ae04b] (nop2) dp2acc.mixed.low r18.z, r18.w, r8.y, r18.z
649[66bd0018_4018604b] dp2acc.mixed.high r6.x, r18.w, r30.z, r6.x
650[6690804b_404a604b] dp2acc.mixed.high r18.w, r18.w, r8.y, r18.z
651[c0060047_04c400a1] ldg.a.u32 r17.w, g[r4.x+(r20.x<<2)], 4
652[300cc020_00000047] (sy)mov.u32u32 r8.x, r17.w
653[669c0046_0046e047] (nop2) dp2acc.mixed.low r17.z, r17.w, r14.x, r17.z
654[66938079_00796020] dp2acc.mixed.low r30.y, r8.x, r9.w, r30.y
655[200cc020_00000047] mov.u32u32 r8.x, r17.w
656[669c0047_4046e047] (nop2) dp2acc.mixed.high r17.w, r17.w, r14.x, r17.z
657[66938027_40796020] dp2acc.mixed.high r9.w, r8.x, r9.w, r30.y
658[669d0047_0047e048] (nop2) dp2acc.mixed.low r17.w, r18.x, r14.z, r17.w
659[669b0827_0027e048] (nop3) dp2acc.mixed.low r9.w, r18.x, r13.z, r9.w
660[669b0036_40276048] dp2acc.mixed.high r13.z, r18.x, r13.z, r9.w
661[669d0048_4047e048] (nop2) dp2acc.mixed.high r18.x, r18.x, r14.z, r17.w
662[669b8036_00366049] dp2acc.mixed.low r13.z, r18.y, r13.w, r13.z
663[669d8048_0048e049] (nop2) dp2acc.mixed.low r18.x, r18.y, r14.w, r18.x
664[669b8037_40366049] dp2acc.mixed.high r13.w, r18.y, r13.w, r13.z
665[669d8049_4048e049] (nop2) dp2acc.mixed.high r18.y, r18.y, r14.w, r18.x
666[66bd0037_0037604a] dp2acc.mixed.low r13.w, r18.z, r30.z, r13.w
667[66908049_0049e04a] (nop2) dp2acc.mixed.low r18.y, r18.z, r8.y, r18.y
668[66bd007a_4037604a] dp2acc.mixed.high r30.z, r18.z, r30.z, r13.w
669[6690804a_4049604a] dp2acc.mixed.high r18.z, r18.z, r8.y, r18.y
670[c0060020_04c40053] ldg.a.u32 r8.x, g[r4.x+(r10.y<<2)], 4
671[c0060043_04c400a3] ldg.a.u32 r16.w, g[r4.x+(r20.y<<2)], 4
672[769e0016_00166043] (sy)dp2acc.mixed.low r5.z, r16.w, r15.x, r5.z
673[66a0004d_004d6043] dp2acc.mixed.low r19.y, r16.w, r16.x, r19.y
674[669e000f_000f6020] dp2acc.mixed.low r3.w, r8.x, r15.x, r3.w
675[66a00025_00256020] dp2acc.mixed.low r9.y, r8.x, r16.x, r9.y
676[669e0016_40166043] dp2acc.mixed.high r5.z, r16.w, r15.x, r5.z
677[66a00043_404d6043] dp2acc.mixed.high r16.w, r16.w, r16.x, r19.y
678[c006004c_04c400a5] ldg.a.u32 r19.x, g[r4.x+(r20.z<<2)], 4
679[00001000_00000000] (ss)nop
680[c0060050_04c400a7] ldg.a.u32 r20.x, g[r4.x+(r20.w<<2)], 4
681[669e000f_400f6020] dp2acc.mixed.high r3.w, r8.x, r15.x, r3.w
682[66a00020_40256020] dp2acc.mixed.high r8.x, r8.x, r16.x, r9.y
683[66a10843_00436044] (nop1) dp2acc.mixed.low r16.w, r17.x, r16.z, r16.w
684[669f000f_000f6021] dp2acc.mixed.low r3.w, r8.y, r15.z, r3.w
685[66a10020_0020e021] (nop2) dp2acc.mixed.low r8.x, r8.y, r16.z, r8.x
686[669f000f_400f6021] dp2acc.mixed.high r3.w, r8.y, r15.z, r3.w
687[66a10021_40206021] dp2acc.mixed.high r8.y, r8.y, r16.z, r8.x
688[200cc020_00000023] mov.u32u32 r8.x, r8.w
689[00000000_00000000] nop
690[669f800f_000f6022] dp2acc.mixed.low r3.w, r8.z, r15.w, r3.w
691[669e8021_0021e022] (nop2) dp2acc.mixed.low r8.y, r8.z, r15.y, r8.y
692[669f800f_400f6022] dp2acc.mixed.high r3.w, r8.z, r15.w, r3.w
693[669e8022_40216022] dp2acc.mixed.high r8.z, r8.z, r15.y, r8.y
694[200cc021_00000044] mov.u32u32 r8.y, r17.x
695[00000000_00000000] nop
696[66bd800f_000f6020] dp2acc.mixed.low r3.w, r8.x, r30.w, r3.w
697[200cc020_00000023] mov.u32u32 r8.x, r8.w
698[669f0016_00166021] dp2acc.mixed.low r5.z, r8.y, r15.z, r5.z
699[200cc021_00000044] mov.u32u32 r8.y, r17.x
700[66a10044_40436044] dp2acc.mixed.high r17.x, r17.x, r16.z, r16.w
701[66bd800f_400f6020] dp2acc.mixed.high r3.w, r8.x, r30.w, r3.w
702[668f8022_00226023] dp2acc.mixed.low r8.z, r8.w, r7.w, r8.z
703[669f0016_40166021] dp2acc.mixed.high r5.z, r8.y, r15.z, r5.z
704[669e8844_00446045] (nop1) dp2acc.mixed.low r17.x, r17.y, r15.y, r17.x
705[668f8023_40226023] dp2acc.mixed.high r8.w, r8.w, r7.w, r8.z
706[669f8816_0016e045] (nop3) dp2acc.mixed.low r5.z, r17.y, r15.w, r5.z
707[669f8016_40166045] dp2acc.mixed.high r5.z, r17.y, r15.w, r5.z
708[669e8045_4044e045] (nop2) dp2acc.mixed.high r17.y, r17.y, r15.y, r17.x
709[66bd8016_00166046] dp2acc.mixed.low r5.z, r17.z, r30.w, r5.z
710[668f8045_0045e046] (nop2) dp2acc.mixed.low r17.y, r17.z, r7.w, r17.y
711[66bd8016_40166046] dp2acc.mixed.high r5.z, r17.z, r30.w, r5.z
712[668f8046_40456046] dp2acc.mixed.high r17.z, r17.z, r7.w, r17.y
713[300cc021_0000004c] (sy)mov.u32u32 r8.y, r19.x
714[66a0004b_004b604c] dp2acc.mixed.low r18.w, r19.x, r16.x, r18.w
715[200cc020_00000053] mov.u32u32 r8.x, r20.w
716[00000000_00000000] nop
717[669e0018_00186021] dp2acc.mixed.low r6.x, r8.y, r15.x, r6.x
718[200cc021_0000004c] mov.u32u32 r8.y, r19.x
719[66a0004c_404be04c] (nop2) dp2acc.mixed.high r19.x, r19.x, r16.x, r18.w
720[669e0018_40186021] dp2acc.mixed.high r6.x, r8.y, r15.x, r6.x
721[200cc021_00000050] mov.u32u32 r8.y, r20.x
722[66a1084c_004c604d] (nop1) dp2acc.mixed.low r19.x, r19.y, r16.z, r19.x
723[669f0018_0018604d] dp2acc.mixed.low r6.x, r19.y, r15.z, r6.x
724[669e007a_007a6021] dp2acc.mixed.low r30.z, r8.y, r15.x, r30.z
725[200cc021_00000050] mov.u32u32 r8.y, r20.x
726[00000000_00000000] nop
727[669f0018_4018604d] dp2acc.mixed.high r6.x, r19.y, r15.z, r6.x
728[66a1004d_404c604d] dp2acc.mixed.high r19.y, r19.y, r16.z, r19.x
729[669e003c_407a6021] dp2acc.mixed.high r15.x, r8.y, r15.x, r30.z
730[200cc021_00000050] mov.u32u32 r8.y, r20.x
731[669f8018_0018604e] dp2acc.mixed.low r6.x, r19.z, r15.w, r6.x
732[669e804d_004d604e] dp2acc.mixed.low r19.y, r19.z, r15.y, r19.y
733[669f003c_003c6051] dp2acc.mixed.low r15.x, r20.y, r15.z, r15.x
734[66a0004a_004a6021] dp2acc.mixed.low r18.z, r8.y, r16.x, r18.z
735[200cc021_00000050] mov.u32u32 r8.y, r20.x
736[669f8018_4018604e] dp2acc.mixed.high r6.x, r19.z, r15.w, r6.x
737[669f003e_403c6051] dp2acc.mixed.high r15.z, r20.y, r15.z, r15.x
738[669e804e_404d604e] dp2acc.mixed.high r19.z, r19.z, r15.y, r19.y
739[66a00050_404a6021] dp2acc.mixed.high r20.x, r8.y, r16.x, r18.z
740[66bd8018_0018604f] dp2acc.mixed.low r6.x, r19.w, r30.w, r6.x
741[669f803e_003e6052] dp2acc.mixed.low r15.z, r20.z, r15.w, r15.z
742[668f804e_004e604f] dp2acc.mixed.low r19.z, r19.w, r7.w, r19.z
743[66a10050_00506051] dp2acc.mixed.low r20.x, r20.y, r16.z, r20.x
744[66bd8018_4018604f] dp2acc.mixed.high r6.x, r19.w, r30.w, r6.x
745[669f803f_403e6052] dp2acc.mixed.high r15.w, r20.z, r15.w, r15.z
746[668f804f_404e604f] dp2acc.mixed.high r19.w, r19.w, r7.w, r19.z
747[66a10851_40506051] (nop1) dp2acc.mixed.high r20.y, r20.y, r16.z, r20.x
748[66bd803f_003f6020] dp2acc.mixed.low r15.w, r8.x, r30.w, r15.w
749[200cc020_00000053] mov.u32u32 r8.x, r20.w
750[669e8051_0051e052] (nop2) dp2acc.mixed.low r20.y, r20.z, r15.y, r20.y
751[66bd807b_403f6020] dp2acc.mixed.high r30.w, r8.x, r30.w, r15.w
752[669e8852_4051e052] (nop3) dp2acc.mixed.high r20.z, r20.z, r15.y, r20.y
753[668f8852_0052e053] (nop3) dp2acc.mixed.low r20.z, r20.w, r7.w, r20.z
754[668f8053_40526053] dp2acc.mixed.high r20.w, r20.w, r7.w, r20.z
755[c006001f_04c50033] ldg.a.u32 r7.w, g[r5.x+(r6.y<<2)], 4
756[c006003a_04c50035] ldg.a.u32 r14.z, g[r5.x+(r6.z<<2)], 4
757[c006003e_04c40055] ldg.a.u32 r15.z, g[r4.x+(r10.z<<2)], 4
758[c0060042_04c400a9] ldg.a.u32 r16.z, g[r4.x+(r21.x<<2)], 4
759[c0060047_04c400ab] ldg.a.u32 r17.w, g[r4.x+(r21.y<<2)], 4
760[c006004b_04c400ad] ldg.a.u32 r18.w, g[r4.x+(r21.z<<2)], 4
761[53900027_1020001f] (sy)and.b r9.w, r7.w, c8.x
762[200cc01a_0000004b] mov.u32u32 r6.z, r18.w
763[640f8436_00173002] shrm r13.z, 2, r7.w, r5.w
764[200cc019_00000048] mov.u32u32 r6.y, r18.x
765[6693800f_000f603e] dp2acc.mixed.low r3.w, r15.z, r9.w, r3.w
766[66938016_00166042] dp2acc.mixed.low r5.z, r16.z, r9.w, r5.z
767[66938018_00186047] dp2acc.mixed.low r6.x, r17.w, r9.w, r6.x
768[6693807b_007b601a] dp2acc.mixed.low r30.w, r6.z, r9.w, r30.w
769[200cc01a_0000004b] mov.u32u32 r6.z, r18.w
770[6693800f_400f603e] dp2acc.mixed.high r3.w, r15.z, r9.w, r3.w
771[66938016_40166042] dp2acc.mixed.high r5.z, r16.z, r9.w, r5.z
772[66938018_40186047] dp2acc.mixed.high r6.x, r17.w, r9.w, r6.x
773[66938027_407b601a] dp2acc.mixed.high r9.w, r6.z, r9.w, r30.w
774[669b000f_000f603f] dp2acc.mixed.low r3.w, r15.w, r13.z, r3.w
775[669b0016_00166043] dp2acc.mixed.low r5.z, r16.w, r13.z, r5.z
776[669b0018_00186019] dp2acc.mixed.low r6.x, r6.y, r13.z, r6.x
777[669b0027_0027604c] dp2acc.mixed.low r9.w, r19.x, r13.z, r9.w
778[200cc019_00000048] mov.u32u32 r6.y, r18.x
779[669b000f_400f603f] dp2acc.mixed.high r3.w, r15.w, r13.z, r3.w
780[669b0016_40166043] dp2acc.mixed.high r5.z, r16.w, r13.z, r5.z
781[43900078_1020003a] and.b r30.x, r14.z, c8.x
782[669b0018_40186019] dp2acc.mixed.high r6.x, r6.y, r13.z, r6.x
783[669b0036_4027604c] dp2acc.mixed.high r13.z, r19.x, r13.z, r9.w
784[c0060027_04c40057] ldg.a.u32 r9.w, g[r4.x+(r10.w<<2)], 4
785[641d047c_00173002] shrm r31.x, 2, r14.z, r5.w
786[66bc0023_0023603e] dp2acc.mixed.low r8.w, r15.z, r30.x, r8.w
787[640f8437_00173004] shrm r13.w, 4, r7.w, r5.w
788[641d047f_00173004] shrm r31.w, 4, r14.z, r5.w
789[66bc004f_004f6047] dp2acc.mixed.low r19.w, r17.w, r30.x, r19.w
790[66bc003e_4023603e] dp2acc.mixed.high r15.z, r15.z, r30.x, r8.w
791[669b800f_000f6040] dp2acc.mixed.low r3.w, r16.x, r13.w, r3.w
792[200cc01a_00000041] mov.u32u32 r6.z, r16.y
793[640f841f_00173006] shrm r7.w, 6, r7.w, r5.w
794[66be003e_003e603f] dp2acc.mixed.low r15.z, r15.w, r31.x, r15.z
795[66bc0047_404f6047] dp2acc.mixed.high r17.w, r17.w, r30.x, r19.w
796[669b800f_400f6040] dp2acc.mixed.high r3.w, r16.x, r13.w, r3.w
797[641d043a_00173006] shrm r14.z, 6, r14.z, r5.w
798[66be003f_403e603f] dp2acc.mixed.high r15.w, r15.w, r31.x, r15.z
799[66be0047_00476048] dp2acc.mixed.low r17.w, r18.x, r31.x, r17.w
800[668f800f_000f601a] dp2acc.mixed.low r3.w, r6.z, r7.w, r3.w
801[200cc01a_00000041] mov.u32u32 r6.z, r16.y
802[66bf803f_003f6040] dp2acc.mixed.low r15.w, r16.x, r31.w, r15.w
803[66be0048_40476048] dp2acc.mixed.high r18.x, r18.x, r31.x, r17.w
804[43900047_10200020] and.b r17.w, r8.x, c8.x
805[668f800f_400f601a] dp2acc.mixed.high r3.w, r6.z, r7.w, r3.w
806[66bf8040_403f6040] dp2acc.mixed.high r16.x, r16.x, r31.w, r15.w
807[43900079_1020003b] and.b r30.y, r14.w, c8.x
808[200cc019_00000042] mov.u32u32 r6.y, r16.z
809[669b8016_00166044] dp2acc.mixed.low r5.z, r17.x, r13.w, r5.z
810[669d0040_00406041] dp2acc.mixed.low r16.x, r16.y, r14.z, r16.x
811[66bc0053_0053604b] dp2acc.mixed.low r20.w, r18.w, r30.x, r20.w
812[66bc0046_00466019] dp2acc.mixed.low r17.z, r6.y, r30.x, r17.z
813[200cc019_00000042] mov.u32u32 r6.y, r16.z
814[669d0041_40406041] dp2acc.mixed.high r16.y, r16.y, r14.z, r16.x
815[669b8016_40166044] dp2acc.mixed.high r5.z, r17.x, r13.w, r5.z
816[669b8018_00186049] dp2acc.mixed.low r6.x, r18.y, r13.w, r6.x
817[66bc0042_40466019] dp2acc.mixed.high r16.z, r6.y, r30.x, r17.z
818[66bc004b_4053604b] dp2acc.mixed.high r18.w, r18.w, r30.x, r20.w
819[668f8016_00166045] dp2acc.mixed.low r5.z, r17.y, r7.w, r5.z
820[669b8018_40186049] dp2acc.mixed.high r6.x, r18.y, r13.w, r6.x
821[66be0042_00426043] dp2acc.mixed.low r16.z, r16.w, r31.x, r16.z
822[66be004b_004b604c] dp2acc.mixed.low r18.w, r19.x, r31.x, r18.w
823[668f8016_40166045] dp2acc.mixed.high r5.z, r17.y, r7.w, r5.z
824[668f8018_0018604a] dp2acc.mixed.low r6.x, r18.z, r7.w, r6.x
825[66be0043_40426043] dp2acc.mixed.high r16.w, r16.w, r31.x, r16.z
826[66be004c_404b604c] dp2acc.mixed.high r19.x, r19.x, r31.x, r18.w
827[6410044b_00173002] shrm r18.w, 2, r8.x, r5.w
828[668f8018_4018604a] dp2acc.mixed.high r6.x, r18.z, r7.w, r6.x
829[66bf8043_00436044] dp2acc.mixed.low r16.w, r17.x, r31.w, r16.w
830[669b8036_0036604d] dp2acc.mixed.low r13.z, r19.y, r13.w, r13.z
831[66bf804c_004c604d] dp2acc.mixed.low r19.x, r19.y, r31.w, r19.x
832[66bf8048_00486049] dp2acc.mixed.low r18.x, r18.y, r31.w, r18.x
833[66bf8044_40436044] dp2acc.mixed.high r17.x, r17.x, r31.w, r16.w
834[669b8037_4036604d] dp2acc.mixed.high r13.w, r19.y, r13.w, r13.z
835[66bf804d_404c604d] dp2acc.mixed.high r19.y, r19.y, r31.w, r19.x
836[6410044c_00173004] shrm r19.x, 4, r8.x, r5.w
837[669d0044_00446045] dp2acc.mixed.low r17.x, r17.y, r14.z, r17.x
838[66bf8049_40486049] dp2acc.mixed.high r18.y, r18.y, r31.w, r18.x
839[64110454_00173002] shrm r21.x, 2, r8.z, r5.w
840[64110455_00173004] shrm r21.y, 4, r8.z, r5.w
841[669d0045_40446045] dp2acc.mixed.high r17.y, r17.y, r14.z, r17.x
842[669d0049_0049604a] dp2acc.mixed.low r18.y, r18.z, r14.z, r18.y
843[668f8037_0037604e] dp2acc.mixed.low r13.w, r19.z, r7.w, r13.w
844[669d004d_004d604e] dp2acc.mixed.low r19.y, r19.z, r14.z, r19.y
845[64100420_00173006] shrm r8.x, 6, r8.x, r5.w
846[669d004a_4049604a] dp2acc.mixed.high r18.z, r18.z, r14.z, r18.y
847[43900049_10200022] and.b r18.y, r8.z, c8.x
848[64110422_00173006] shrm r8.z, 6, r8.z, r5.w
849[668f801f_4037604e] dp2acc.mixed.high r7.w, r19.z, r7.w, r13.w
850[669d004e_404d604e] dp2acc.mixed.high r19.z, r19.z, r14.z, r19.y
851[641d844d_00173002] shrm r19.y, 2, r14.w, r5.w
852[641d844f_00173004] shrm r19.w, 4, r14.w, r5.w
853[641d843b_00173006] shrm r14.w, 6, r14.w, r5.w
854[4390007a_1020003c] and.b r30.z, r15.x, c8.x
855[43900048_10200021] and.b r18.x, r8.y, c8.x
856[64108450_00173002] shrm r20.x, 2, r8.y, r5.w
857[641e0452_00173002] shrm r20.z, 2, r15.x, r5.w
858[64108451_00173004] shrm r20.y, 4, r8.y, r5.w
859[641e0453_00173004] shrm r20.w, 4, r15.x, r5.w
860[64108421_00173006] shrm r8.y, 6, r8.y, r5.w
861[641e043c_00173006] shrm r15.x, 6, r15.x, r5.w
862[4390007b_1020003d] and.b r30.w, r15.y, c8.x
863[641e8456_00173002] shrm r21.z, 2, r15.y, r5.w
864[641e8478_00173004] shrm r30.x, 4, r15.y, r5.w
865[641e843d_00173006] shrm r15.y, 6, r15.y, r5.w
866[300cc01a_00000027] (sy)mov.u32u32 r6.z, r9.w
867[00000200_00000000] (rpt2)nop
868[66a3800f_000f601a] dp2acc.mixed.low r3.w, r6.z, r17.w, r3.w
869[200cc01a_00000027] mov.u32u32 r6.z, r9.w
870[00000200_00000000] (rpt2)nop
871[66bc8041_0041601a] dp2acc.mixed.low r16.y, r6.z, r30.y, r16.y
872[200cc01a_00000027] mov.u32u32 r6.z, r9.w
873[00000200_00000000] (rpt2)nop
874[66a3800f_400f601a] dp2acc.mixed.high r3.w, r6.z, r17.w, r3.w
875[200cc01a_00000027] mov.u32u32 r6.z, r9.w
876[00000100_00000000] (rpt1)nop
877[66a5800f_000f6028] dp2acc.mixed.low r3.w, r10.x, r18.w, r3.w
878[66bc8027_4041601a] dp2acc.mixed.high r9.w, r6.z, r30.y, r16.y
879[c006003e_04c400af] ldg.a.u32 r15.z, g[r4.x+(r21.w<<2)], 4
880[00000100_00000000] (rpt1)nop
881[66a5800f_400f6028] dp2acc.mixed.high r3.w, r10.x, r18.w, r3.w
882[66a68027_0027e028] (nop2) dp2acc.mixed.low r9.w, r10.x, r19.y, r9.w
883[66a6000f_000f6029] dp2acc.mixed.low r3.w, r10.y, r19.x, r3.w
884[66a68028_4027e028] (nop2) dp2acc.mixed.high r10.x, r10.x, r19.y, r9.w
885[66a6000f_400f6029] dp2acc.mixed.high r3.w, r10.y, r19.x, r3.w
886[66a78028_0028e029] (nop2) dp2acc.mixed.low r10.x, r10.y, r19.w, r10.x
887[6690000f_000f602a] dp2acc.mixed.low r3.w, r10.z, r8.x, r3.w
888[66a78029_4028e029] (nop2) dp2acc.mixed.high r10.y, r10.y, r19.w, r10.x
889[6690000f_400f602a] dp2acc.mixed.high r3.w, r10.z, r8.x, r3.w
890[669d8829_0029e02a] (nop3) dp2acc.mixed.low r10.y, r10.z, r14.w, r10.y
891[669d802a_4029602a] dp2acc.mixed.high r10.z, r10.z, r14.w, r10.y
892[76a38016_0016603e] (sy)dp2acc.mixed.low r5.z, r15.z, r17.w, r5.z
893[66bc8045_0045603e] dp2acc.mixed.low r17.y, r15.z, r30.y, r17.y
894[200cc019_00000040] mov.u32u32 r6.y, r16.x
895[00000000_00000000] nop
896[66a38016_4016603e] dp2acc.mixed.high r5.z, r15.z, r17.w, r5.z
897[66bc803e_4045603e] dp2acc.mixed.high r15.z, r15.z, r30.y, r17.y
898[c0060042_04c400b1] ldg.a.u32 r16.z, g[r4.x+(r22.x<<2)], 4
899[00000100_00000000] (rpt1)nop
900[66a58016_0016603f] dp2acc.mixed.low r5.z, r15.w, r18.w, r5.z
901[66a6803e_003ee03f] (nop2) dp2acc.mixed.low r15.z, r15.w, r19.y, r15.z
902[66a58016_4016603f] dp2acc.mixed.high r5.z, r15.w, r18.w, r5.z
903[66a6803f_403ee03f] (nop2) dp2acc.mixed.high r15.w, r15.w, r19.y, r15.z
904[66a60016_00166019] dp2acc.mixed.low r5.z, r6.y, r19.x, r5.z
905[200cc019_00000040] mov.u32u32 r6.y, r16.x
906[66a7803f_003fe040] (nop2) dp2acc.mixed.low r15.w, r16.x, r19.w, r15.w
907[66a60016_40166019] dp2acc.mixed.high r5.z, r6.y, r19.x, r5.z
908[66a78040_403fe040] (nop2) dp2acc.mixed.high r16.x, r16.x, r19.w, r15.w
909[66900016_00166041] dp2acc.mixed.low r5.z, r16.y, r8.x, r5.z
910[669d8040_0040e041] (nop2) dp2acc.mixed.low r16.x, r16.y, r14.w, r16.x
911[66900016_40166041] dp2acc.mixed.high r5.z, r16.y, r8.x, r5.z
912[669d8041_40406041] dp2acc.mixed.high r16.y, r16.y, r14.w, r16.x
913[76a38018_00186042] (sy)dp2acc.mixed.low r6.x, r16.z, r17.w, r6.x
914[200cc019_00000044] mov.u32u32 r6.y, r17.x
915[66bc884a_004a6042] (nop1) dp2acc.mixed.low r18.z, r16.z, r30.y, r18.z
916[66a38818_40186042] (nop1) dp2acc.mixed.high r6.x, r16.z, r17.w, r6.x
917[66bc8842_404a6042] (nop1) dp2acc.mixed.high r16.z, r16.z, r30.y, r18.z
918[66a58818_00186043] (nop1) dp2acc.mixed.low r6.x, r16.w, r18.w, r6.x
919[66a68842_00426043] (nop1) dp2acc.mixed.low r16.z, r16.w, r19.y, r16.z
920[66a58818_40186043] (nop1) dp2acc.mixed.high r6.x, r16.w, r18.w, r6.x
921[66a68843_40426043] (nop1) dp2acc.mixed.high r16.w, r16.w, r19.y, r16.z
922[66a60018_00186019] dp2acc.mixed.low r6.x, r6.y, r19.x, r6.x
923[200cc019_00000044] mov.u32u32 r6.y, r17.x
924[66a78043_0043e044] (nop2) dp2acc.mixed.low r16.w, r17.x, r19.w, r16.w
925[66a60018_40186019] dp2acc.mixed.high r6.x, r6.y, r19.x, r6.x
926[200cc019_00000022] mov.u32u32 r6.y, r8.z
927[c0060022_04c400b3] ldg.a.u32 r8.z, g[r4.x+(r22.y<<2)], 4
928[66a78844_40436044] (nop1) dp2acc.mixed.high r17.x, r17.x, r19.w, r16.w
929[66900818_00186045] (nop1) dp2acc.mixed.low r6.x, r17.y, r8.x, r6.x
930[669d8844_00446045] (nop1) dp2acc.mixed.low r17.x, r17.y, r14.w, r17.x
931[66900818_40186045] (nop1) dp2acc.mixed.high r6.x, r17.y, r8.x, r6.x
932[669d8045_40446045] dp2acc.mixed.high r17.y, r17.y, r14.w, r17.x
933[76a3801f_001f6022] (sy)dp2acc.mixed.low r7.w, r8.z, r17.w, r7.w
934[200cc01a_00000023] mov.u32u32 r6.z, r8.w
935[66bc884e_004e6022] (nop1) dp2acc.mixed.low r19.z, r8.z, r30.y, r19.z
936[66a38847_401f6022] (nop1) dp2acc.mixed.high r17.w, r8.z, r17.w, r7.w
937[66bc8822_404e6022] (nop1) dp2acc.mixed.high r8.z, r8.z, r30.y, r19.z
938[66a58047_0047601a] dp2acc.mixed.low r17.w, r6.z, r18.w, r17.w
939[200cc01a_00000023] mov.u32u32 r6.z, r8.w
940[66a68022_0022e023] (nop2) dp2acc.mixed.low r8.z, r8.w, r19.y, r8.z
941[66a5804b_4047601a] dp2acc.mixed.high r18.w, r6.z, r18.w, r17.w
942[66a68023_4022e023] (nop2) dp2acc.mixed.high r8.w, r8.w, r19.y, r8.z
943[66a6004b_004b6024] dp2acc.mixed.low r18.w, r9.x, r19.x, r18.w
944[66a78023_0023e024] (nop2) dp2acc.mixed.low r8.w, r9.x, r19.w, r8.w
945[66a6004c_404b6024] dp2acc.mixed.high r19.x, r9.x, r19.x, r18.w
946[66a78024_4023e024] (nop2) dp2acc.mixed.high r9.x, r9.x, r19.w, r8.w
947[6690004c_004c6025] dp2acc.mixed.low r19.x, r9.y, r8.x, r19.x
948[669d8024_0024e025] (nop2) dp2acc.mixed.low r9.x, r9.y, r14.w, r9.x
949[66900020_404c6025] dp2acc.mixed.high r8.x, r9.y, r8.x, r19.x
950[c006004a_04c40059] ldg.a.u32 r18.z, g[r4.x+(r11.x<<2)], 4
951[c0060057_04c400b5] ldg.a.u32 r21.w, g[r4.x+(r22.z<<2)], 4
952[669d8025_40246025] dp2acc.mixed.high r9.y, r9.y, r14.w, r9.x
953[300cc01f_0000004a] (sy)mov.u32u32 r7.w, r18.z
954[66a4000f_000f604a] dp2acc.mixed.low r3.w, r18.z, r18.x, r3.w
955[66a40016_00166057] dp2acc.mixed.low r5.z, r21.w, r18.x, r5.z
956[66bd0041_00416057] dp2acc.mixed.low r16.y, r21.w, r30.z, r16.y
957[66bd002a_002a601f] dp2acc.mixed.low r10.z, r7.w, r30.z, r10.z
958[200cc01f_0000004a] mov.u32u32 r7.w, r18.z
959[66a4000f_400f604a] dp2acc.mixed.high r3.w, r18.z, r18.x, r3.w
960[66a40016_40166057] dp2acc.mixed.high r5.z, r21.w, r18.x, r5.z
961[66bd0057_40416057] dp2acc.mixed.high r21.w, r21.w, r30.z, r16.y
962[66bd004a_402a601f] dp2acc.mixed.high r18.z, r7.w, r30.z, r10.z
963[c0060027_04c400b7] ldg.a.u32 r9.w, g[r4.x+(r22.w<<2)], 4
964[c006003e_04c400b9] ldg.a.u32 r15.z, g[r4.x+(r23.x<<2)], 4
965[66a8000f_000f604b] dp2acc.mixed.low r3.w, r18.w, r20.x, r3.w
966[200cc01a_0000004d] mov.u32u32 r6.z, r19.y
967[200cc01f_00000058] mov.u32u32 r7.w, r22.x
968[66a9004a_004a604b] dp2acc.mixed.low r18.z, r18.w, r20.z, r18.z
969[66a8000f_400f604b] dp2acc.mixed.high r3.w, r18.w, r20.x, r3.w
970[66a90057_00576058] dp2acc.mixed.low r21.w, r22.x, r20.z, r21.w
971[66a80016_0016601f] dp2acc.mixed.low r5.z, r7.w, r20.x, r5.z
972[66a9004b_404a604b] dp2acc.mixed.high r18.w, r18.w, r20.z, r18.z
973[66a8800f_000f604c] dp2acc.mixed.low r3.w, r19.x, r20.y, r3.w
974[200cc01f_00000058] mov.u32u32 r7.w, r22.x
975[66a90058_40576058] dp2acc.mixed.high r22.x, r22.x, r20.z, r21.w
976[66a9804b_004b604c] dp2acc.mixed.low r18.w, r19.x, r20.w, r18.w
977[66a8800f_400f604c] dp2acc.mixed.high r3.w, r19.x, r20.y, r3.w
978[66a80016_4016601f] dp2acc.mixed.high r5.z, r7.w, r20.x, r5.z
979[66a98058_00586059] dp2acc.mixed.low r22.x, r22.y, r20.w, r22.x
980[66a9804c_404b604c] dp2acc.mixed.high r19.x, r19.x, r20.w, r18.w
981[6690800f_000f601a] dp2acc.mixed.low r3.w, r6.z, r8.y, r3.w
982[200cc01a_0000004d] mov.u32u32 r6.z, r19.y
983[66a88016_00166059] dp2acc.mixed.low r5.z, r22.y, r20.y, r5.z
984[669e084c_004c604d] (nop1) dp2acc.mixed.low r19.x, r19.y, r15.x, r19.x
985[6690800f_400f601a] dp2acc.mixed.high r3.w, r6.z, r8.y, r3.w
986[66a88016_40166059] dp2acc.mixed.high r5.z, r22.y, r20.y, r5.z
987[669e004d_404c604d] dp2acc.mixed.high r19.y, r19.y, r15.x, r19.x
988[66a98859_40586059] (nop1) dp2acc.mixed.high r22.y, r22.y, r20.w, r22.x
989[66908816_0016605a] (nop1) dp2acc.mixed.low r5.z, r22.z, r8.y, r5.z
990[669e0859_0059605a] (nop1) dp2acc.mixed.low r22.y, r22.z, r15.x, r22.y
991[66908816_4016605a] (nop1) dp2acc.mixed.high r5.z, r22.z, r8.y, r5.z
992[669e005a_4059605a] dp2acc.mixed.high r22.z, r22.z, r15.x, r22.y
993[76a40018_00186027] (sy)dp2acc.mixed.low r6.x, r9.w, r18.x, r6.x
994[66bd0045_00456027] dp2acc.mixed.low r17.y, r9.w, r30.z, r17.y
995[200cc01f_00000028] mov.u32u32 r7.w, r10.x
996[200cc01a_00000041] mov.u32u32 r6.z, r16.y
997[66a40018_40186027] dp2acc.mixed.high r6.x, r9.w, r18.x, r6.x
998[66bd0027_40456027] dp2acc.mixed.high r9.w, r9.w, r30.z, r17.y
999[c0060042_04c4005b] ldg.a.u32 r16.z, g[r4.x+(r11.y<<2)], 4
1000[66bd0825_0025603e] (nop1) dp2acc.mixed.low r9.y, r15.z, r30.z, r9.y
1001[66a80018_0018601f] dp2acc.mixed.low r6.x, r7.w, r20.x, r6.x
1002[200cc01f_00000028] mov.u32u32 r7.w, r10.x
1003[66a90027_0027e028] (nop2) dp2acc.mixed.low r9.w, r10.x, r20.z, r9.w
1004[66a80018_4018601f] dp2acc.mixed.high r6.x, r7.w, r20.x, r6.x
1005[200cc01f_0000003e] mov.u32u32 r7.w, r15.z
1006[66a90828_40276028] (nop1) dp2acc.mixed.high r10.x, r10.x, r20.z, r9.w
1007[66a88018_00186029] dp2acc.mixed.low r6.x, r10.y, r20.y, r6.x
1008[66a40020_0020601f] dp2acc.mixed.low r8.x, r7.w, r18.x, r8.x
1009[200cc01f_0000003e] mov.u32u32 r7.w, r15.z
1010[66bd003e_4025603e] dp2acc.mixed.high r15.z, r15.z, r30.z, r9.y
1011[66a88018_40186029] dp2acc.mixed.high r6.x, r10.y, r20.y, r6.x
1012[66a98028_00286029] dp2acc.mixed.low r10.x, r10.y, r20.w, r10.x
1013[66a40048_4020601f] dp2acc.mixed.high r18.x, r7.w, r18.x, r8.x
1014[66a9003e_003e603f] dp2acc.mixed.low r15.z, r15.w, r20.z, r15.z
1015[66908018_0018602a] dp2acc.mixed.low r6.x, r10.z, r8.y, r6.x
1016[66a98029_40286029] dp2acc.mixed.high r10.y, r10.y, r20.w, r10.x
1017[66a80848_0048603f] (nop1) dp2acc.mixed.low r18.x, r15.w, r20.x, r18.x
1018[66908018_4018602a] dp2acc.mixed.high r6.x, r10.z, r8.y, r6.x
1019[669e0029_0029602a] dp2acc.mixed.low r10.y, r10.z, r15.x, r10.y
1020[66a80050_4048603f] dp2acc.mixed.high r20.x, r15.w, r20.x, r18.x
1021[66a9083f_403e603f] (nop1) dp2acc.mixed.high r15.w, r15.w, r20.z, r15.z
1022[669e002a_4029602a] dp2acc.mixed.high r10.z, r10.z, r15.x, r10.y
1023[66a88050_00506040] dp2acc.mixed.low r20.x, r16.x, r20.y, r20.x
1024[66a9803f_003fe040] (nop2) dp2acc.mixed.low r15.w, r16.x, r20.w, r15.w
1025[66a88051_40506040] dp2acc.mixed.high r20.y, r16.x, r20.y, r20.x
1026[66a98040_403fe040] (nop2) dp2acc.mixed.high r16.x, r16.x, r20.w, r15.w
1027[66908051_0051601a] dp2acc.mixed.low r20.y, r6.z, r8.y, r20.y
1028[200cc01a_00000041] mov.u32u32 r6.z, r16.y
1029[669e0040_0040e041] (nop2) dp2acc.mixed.low r16.x, r16.y, r15.x, r16.x
1030[66908021_4051601a] dp2acc.mixed.high r8.y, r6.z, r8.y, r20.y
1031[669e0041_40406041] dp2acc.mixed.high r16.y, r16.y, r15.x, r16.x
1032[76a4800f_000f6042] (sy)dp2acc.mixed.low r3.w, r16.z, r18.y, r3.w
1033[66bd804d_004d6042] dp2acc.mixed.low r19.y, r16.z, r30.w, r19.y
1034[200cc01a_00000045] mov.u32u32 r6.z, r17.y
1035[00000000_00000000] nop
1036[66a4800f_400f6042] dp2acc.mixed.high r3.w, r16.z, r18.y, r3.w
1037[66bd8042_404d6042] dp2acc.mixed.high r16.z, r16.z, r30.w, r19.y
1038[c006004a_04c400bb] ldg.a.u32 r18.z, g[r4.x+(r23.y<<2)], 4
1039[c006004e_04c400bd] ldg.a.u32 r19.z, g[r4.x+(r23.z<<2)], 4
1040[00000100_00000000] (rpt1)nop
1041[66aa000f_000f6043] dp2acc.mixed.low r3.w, r16.w, r21.x, r3.w
1042[66ab0042_0042e043] (nop2) dp2acc.mixed.low r16.z, r16.w, r21.z, r16.z
1043[66aa000f_400f6043] dp2acc.mixed.high r3.w, r16.w, r21.x, r3.w
1044[66ab0043_4042e043] (nop2) dp2acc.mixed.high r16.w, r16.w, r21.z, r16.z
1045[66aa800f_000f6044] dp2acc.mixed.low r3.w, r17.x, r21.y, r3.w
1046[66bc0043_0043e044] (nop2) dp2acc.mixed.low r16.w, r17.x, r30.x, r16.w
1047[66aa800f_400f6044] dp2acc.mixed.high r3.w, r17.x, r21.y, r3.w
1048[66bc0044_4043e044] (nop2) dp2acc.mixed.high r17.x, r17.x, r30.x, r16.w
1049[668c800f_000f601a] dp2acc.mixed.low r3.w, r6.z, r6.y, r3.w
1050[200cc01a_00000045] mov.u32u32 r6.z, r17.y
1051[669e8044_0044e045] (nop2) dp2acc.mixed.low r17.x, r17.y, r15.y, r17.x
1052[668c800f_400f601a] dp2acc.mixed.high r3.w, r6.z, r6.y, r3.w
1053[669e8045_40446045] dp2acc.mixed.high r17.y, r17.y, r15.y, r17.x
1054[76a48016_0016604a] (sy)dp2acc.mixed.low r5.z, r18.z, r18.y, r5.z
1055[66bd805a_005a604a] dp2acc.mixed.low r22.z, r18.z, r30.w, r22.z
1056[66a48018_0018604e] dp2acc.mixed.low r6.x, r19.z, r18.y, r6.x
1057[66bd802a_002a604e] dp2acc.mixed.low r10.z, r19.z, r30.w, r10.z
1058[66a48016_4016604a] dp2acc.mixed.high r5.z, r18.z, r18.y, r5.z
1059[66bd804a_405a604a] dp2acc.mixed.high r18.z, r18.z, r30.w, r22.z
1060[c0060057_04c400bf] ldg.a.u32 r21.w, g[r4.x+(r23.w<<2)], 4
1061[c006005b_04c50037] ldg.a.u32 r22.w, g[r5.x+(r6.w<<2)], 4
1062[66a48018_4018604e] dp2acc.mixed.high r6.x, r19.z, r18.y, r6.x
1063[66bd804e_402a604e] dp2acc.mixed.high r19.z, r19.z, r30.w, r10.z
1064[66aa0016_0016604b] dp2acc.mixed.low r5.z, r18.w, r21.x, r5.z
1065[66ab004a_004a604b] dp2acc.mixed.low r18.z, r18.w, r21.z, r18.z
1066[66aa0018_0018604f] dp2acc.mixed.low r6.x, r19.w, r21.x, r6.x
1067[66ab004e_004e604f] dp2acc.mixed.low r19.z, r19.w, r21.z, r19.z
1068[66aa0016_4016604b] dp2acc.mixed.high r5.z, r18.w, r21.x, r5.z
1069[66ab004b_404a604b] dp2acc.mixed.high r18.w, r18.w, r21.z, r18.z
1070[66aa0018_4018604f] dp2acc.mixed.high r6.x, r19.w, r21.x, r6.x
1071[66ab004f_404e604f] dp2acc.mixed.high r19.w, r19.w, r21.z, r19.z
1072[66aa8016_0016604c] dp2acc.mixed.low r5.z, r19.x, r21.y, r5.z
1073[66bc004b_004b604c] dp2acc.mixed.low r18.w, r19.x, r30.x, r18.w
1074[66aa8018_00186050] dp2acc.mixed.low r6.x, r20.x, r21.y, r6.x
1075[66bc004f_004f6050] dp2acc.mixed.low r19.w, r20.x, r30.x, r19.w
1076[66aa8016_4016604c] dp2acc.mixed.high r5.z, r19.x, r21.y, r5.z
1077[66bc004c_404b604c] dp2acc.mixed.high r19.x, r19.x, r30.x, r18.w
1078[66aa8018_40186050] dp2acc.mixed.high r6.x, r20.x, r21.y, r6.x
1079[66bc0050_404f6050] dp2acc.mixed.high r20.x, r20.x, r30.x, r19.w
1080[668c8016_0016604d] dp2acc.mixed.low r5.z, r19.y, r6.y, r5.z
1081[669e804c_004c604d] dp2acc.mixed.low r19.x, r19.y, r15.y, r19.x
1082[668c8018_00186051] dp2acc.mixed.low r6.x, r20.y, r6.y, r6.x
1083[669e8050_00506051] dp2acc.mixed.low r20.x, r20.y, r15.y, r20.x
1084[668c8016_4016604d] dp2acc.mixed.high r5.z, r19.y, r6.y, r5.z
1085[669e804d_404c604d] dp2acc.mixed.high r19.y, r19.y, r15.y, r19.x
1086[668c8018_40186051] dp2acc.mixed.high r6.x, r20.y, r6.y, r6.x
1087[669e8051_40506051] dp2acc.mixed.high r20.y, r20.y, r15.y, r20.x
1088[300cc01a_00000057] (sy)mov.u32u32 r6.z, r21.w
1089[4390003e_1020005b] and.b r15.z, r22.w, c8.x
1090[642d8442_00173002] shrm r16.z, 2, r22.w, r5.w
1091[642d8443_00173004] shrm r16.w, 4, r22.w, r5.w
1092[66a48021_0021601a] dp2acc.mixed.low r8.y, r6.z, r18.y, r8.y
1093[200cc01a_00000057] mov.u32u32 r6.z, r21.w
1094[642d845b_00173006] shrm r22.w, 6, r22.w, r5.w
1095[4390003f_1020005c] and.b r15.w, r23.x, c8.x
1096[642e0450_00173002] shrm r20.x, 2, r23.x, r5.w
1097[66a48049_4021601a] dp2acc.mixed.high r18.y, r6.z, r18.y, r8.y
1098[200cc01a_00000057] mov.u32u32 r6.z, r21.w
1099[43900840_1020005d] (nop1) and.b r16.x, r23.y, c8.x
1100[66aa0049_00496058] dp2acc.mixed.low r18.y, r22.x, r21.x, r18.y
1101[66bd8041_0041601a] dp2acc.mixed.low r16.y, r6.z, r30.w, r16.y
1102[200cc01a_00000057] mov.u32u32 r6.z, r21.w
1103[00000000_00000000] nop
1104[66aa0854_40496058] (nop1) dp2acc.mixed.high r21.x, r22.x, r21.x, r18.y
1105[66bd8057_4041601a] dp2acc.mixed.high r21.w, r6.z, r30.w, r16.y
1106[43900041_1020005e] and.b r16.y, r23.z, c8.x
1107[66aa8854_00546059] (nop1) dp2acc.mixed.low r21.x, r22.y, r21.y, r21.x
1108[66ab0857_00576058] (nop1) dp2acc.mixed.low r21.w, r22.x, r21.z, r21.w
1109[66aa8055_40546059] dp2acc.mixed.high r21.y, r22.y, r21.y, r21.x
1110[642e8454_00173002] shrm r21.x, 2, r23.y, r5.w
1111[66ab0858_40576058] (nop1) dp2acc.mixed.high r22.x, r22.x, r21.z, r21.w
1112[668c8855_0055605a] (nop1) dp2acc.mixed.low r21.y, r22.z, r6.y, r21.y
1113[66bc0858_00586059] (nop1) dp2acc.mixed.low r22.x, r22.y, r30.x, r22.x
1114[668c8019_4055605a] dp2acc.mixed.high r6.y, r22.z, r6.y, r21.y
1115[642e8455_00173004] shrm r21.y, 4, r23.y, r5.w
1116[66bc0059_40586059] dp2acc.mixed.high r22.y, r22.y, r30.x, r22.x
1117[c0060078_04c50039] ldg.a.u32 r30.x, g[r5.x+(r7.x<<2)], 4
1118[c006001f_04c4005d] ldg.a.u32 r7.w, g[r4.x+(r11.z<<2)], 4
1119[c0060027_04c400c1] ldg.a.u32 r9.w, g[r4.x+(r24.x<<2)], 4
1120[00001000_00000000] (ss)nop
1121[c006002b_04c400c3] ldg.a.u32 r10.w, g[r4.x+(r24.y<<2)], 4
1122[642e845d_00173006] shrm r23.y, 6, r23.y, r5.w
1123[642f0458_00173002] shrm r22.x, 2, r23.z, r5.w
1124[669e8859_0059e05a] (nop3) dp2acc.mixed.low r22.y, r22.z, r15.y, r22.y
1125[669e805a_4059605a] dp2acc.mixed.high r22.z, r22.z, r15.y, r22.y
1126[c006003a_04c400c5] ldg.a.u32 r14.z, g[r4.x+(r24.z<<2)], 4
1127[642f0459_00173004] shrm r22.y, 4, r23.z, r5.w
1128[642f045e_00173006] shrm r23.z, 6, r23.z, r5.w
1129[769f000f_000f601f] (sy)dp2acc.mixed.low r3.w, r7.w, r15.z, r3.w
1130[669f0016_00166027] dp2acc.mixed.low r5.z, r9.w, r15.z, r5.z
1131[669f0018_0018602b] dp2acc.mixed.low r6.x, r10.w, r15.z, r6.x
1132[669f0019_0019603a] dp2acc.mixed.low r6.y, r14.z, r15.z, r6.y
1133[669f000f_400f601f] dp2acc.mixed.high r3.w, r7.w, r15.z, r3.w
1134[669f0016_40166027] dp2acc.mixed.high r5.z, r9.w, r15.z, r5.z
1135[669f0018_4018602b] dp2acc.mixed.high r6.x, r10.w, r15.z, r6.x
1136[669f003e_4019603a] dp2acc.mixed.high r15.z, r14.z, r15.z, r6.y
1137[200cc019_00000028] mov.u32u32 r6.y, r10.x
1138[66a1000f_000f6020] dp2acc.mixed.low r3.w, r8.x, r16.z, r3.w
1139[200cc01a_00000021] mov.u32u32 r6.z, r8.y
1140[66a1003e_003e603b] dp2acc.mixed.low r15.z, r14.w, r16.z, r15.z
1141[66a10016_00166019] dp2acc.mixed.low r5.z, r6.y, r16.z, r5.z
1142[200cc019_0000002c] mov.u32u32 r6.y, r11.x
1143[66a1000f_400f6020] dp2acc.mixed.high r3.w, r8.x, r16.z, r3.w
1144[43900046_10200078] and.b r17.z, r30.x, c8.x
1145[643c044a_00173002] shrm r18.z, 2, r30.x, r5.w
1146[66a10018_00186019] dp2acc.mixed.low r6.x, r6.y, r16.z, r6.x
1147[200cc019_00000028] mov.u32u32 r6.y, r10.x
1148[66a1800f_000f601a] dp2acc.mixed.low r3.w, r6.z, r16.w, r3.w
1149[200cc01a_00000021] mov.u32u32 r6.z, r8.y
1150[66a3004d_004d6027] dp2acc.mixed.low r19.y, r9.w, r17.z, r19.y
1151[66a10016_40166019] dp2acc.mixed.high r5.z, r6.y, r16.z, r5.z
1152[200cc019_0000002c] mov.u32u32 r6.y, r11.x
1153[66a1800f_400f601a] dp2acc.mixed.high r3.w, r6.z, r16.w, r3.w
1154[200cc01a_0000003d] mov.u32u32 r6.z, r15.y
1155[66a18016_00166029] dp2acc.mixed.low r5.z, r10.y, r16.w, r5.z
1156[66a10018_40186019] dp2acc.mixed.high r6.x, r6.y, r16.z, r6.x
1157[66a10042_403e603b] dp2acc.mixed.high r16.z, r14.w, r16.z, r15.z
1158[200cc019_0000003a] mov.u32u32 r6.y, r14.z
1159[66a18016_40166029] dp2acc.mixed.high r5.z, r10.y, r16.w, r5.z
1160[66a18018_0018602d] dp2acc.mixed.low r6.x, r11.y, r16.w, r6.x
1161[66a18042_0042603c] dp2acc.mixed.low r16.z, r15.x, r16.w, r16.z
1162[66ad800f_000f6022] dp2acc.mixed.low r3.w, r8.z, r22.w, r3.w
1163[66a3005a_005a6019] dp2acc.mixed.low r22.z, r6.y, r17.z, r22.z
1164[66a18018_4018602d] dp2acc.mixed.high r6.x, r11.y, r16.w, r6.x
1165[66a18043_4042603c] dp2acc.mixed.high r16.w, r15.x, r16.w, r16.z
1166[66ad8016_0016602a] dp2acc.mixed.low r5.z, r10.z, r22.w, r5.z
1167[200cc019_0000003a] mov.u32u32 r6.y, r14.z
1168[66ad8018_0018602e] dp2acc.mixed.low r6.x, r11.z, r22.w, r6.x
1169[66ad8043_0043601a] dp2acc.mixed.low r16.w, r6.z, r22.w, r16.w
1170[200cc01a_0000003d] mov.u32u32 r6.z, r15.y
1171[66a30027_404d6027] dp2acc.mixed.high r9.w, r9.w, r17.z, r19.y
1172[c006004c_04c4005f] ldg.a.u32 r19.x, g[r4.x+(r11.w<<2)], 4
1173[c0060060_04c400c7] ldg.a.u32 r24.x, g[r4.x+(r24.w<<2)], 4
1174[66ad800f_400f6022] dp2acc.mixed.high r3.w, r8.z, r22.w, r3.w
1175[66ad8016_4016602a] dp2acc.mixed.high r5.z, r10.z, r22.w, r5.z
1176[66a3003a_405a6019] dp2acc.mixed.high r14.z, r6.y, r17.z, r22.z
1177[66ad8018_4018602e] dp2acc.mixed.high r6.x, r11.z, r22.w, r6.x
1178[66ad805b_4043601a] dp2acc.mixed.high r22.w, r6.z, r22.w, r16.w
1179[c0060019_04c400c9] ldg.a.u32 r6.y, g[r4.x+(r25.x<<2)], 4
1180[66a30045_0045601f] dp2acc.mixed.low r17.y, r7.w, r17.z, r17.y
1181[643c044b_00173004] shrm r18.w, 4, r30.x, r5.w
1182[643c0478_00173006] shrm r30.x, 6, r30.x, r5.w
1183[43900047_10200079] and.b r17.w, r30.y, c8.x
1184[66a3001f_4045601f] dp2acc.mixed.high r7.w, r7.w, r17.z, r17.y
1185[66a30051_0051602b] dp2acc.mixed.low r20.y, r10.w, r17.z, r20.y
1186[66a50027_00276028] dp2acc.mixed.low r9.w, r10.x, r18.z, r9.w
1187[643c8452_00173002] shrm r20.z, 2, r30.y, r5.w
1188[66a5001f_001f6020] dp2acc.mixed.low r7.w, r8.x, r18.z, r7.w
1189[66a3002b_4051602b] dp2acc.mixed.high r10.w, r10.w, r17.z, r20.y
1190[66a50028_40276028] dp2acc.mixed.high r10.x, r10.x, r18.z, r9.w
1191[66a5003a_003a603b] dp2acc.mixed.low r14.z, r14.w, r18.z, r14.z
1192[66a50020_401f6020] dp2acc.mixed.high r8.x, r8.x, r18.z, r7.w
1193[66a5002b_002b602c] dp2acc.mixed.low r10.w, r11.x, r18.z, r10.w
1194[66a58028_00286029] dp2acc.mixed.low r10.x, r10.y, r18.w, r10.x
1195[643c8453_00173004] shrm r20.w, 4, r30.y, r5.w
1196[66a58020_00206021] dp2acc.mixed.low r8.x, r8.y, r18.w, r8.x
1197[66a5002c_402b602c] dp2acc.mixed.high r11.x, r11.x, r18.z, r10.w
1198[66a58029_40286029] dp2acc.mixed.high r10.y, r10.y, r18.w, r10.x
1199[642e0451_00173004] shrm r20.y, 4, r23.x, r5.w
1200[66a58021_40206021] dp2acc.mixed.high r8.y, r8.y, r18.w, r8.x
1201[66a5802c_002c602d] dp2acc.mixed.low r11.x, r11.y, r18.w, r11.x
1202[66a5003b_403a603b] dp2acc.mixed.high r14.w, r14.w, r18.z, r14.z
1203[66bc0029_0029602a] dp2acc.mixed.low r10.y, r10.z, r30.x, r10.y
1204[66bc0021_00216022] dp2acc.mixed.low r8.y, r8.z, r30.x, r8.y
1205[66a5802d_402c602d] dp2acc.mixed.high r11.y, r11.y, r18.w, r11.x
1206[66a5803b_003b603c] dp2acc.mixed.low r14.w, r15.x, r18.w, r14.w
1207[66bc002a_4029602a] dp2acc.mixed.high r10.z, r10.z, r30.x, r10.y
1208[66bc0022_40216022] dp2acc.mixed.high r8.z, r8.z, r30.x, r8.y
1209[66bc002d_002d602e] dp2acc.mixed.low r11.y, r11.z, r30.x, r11.y
1210[66a5803c_403b603c] dp2acc.mixed.high r15.x, r15.x, r18.w, r14.w
1211[642e045c_00173006] shrm r23.x, 6, r23.x, r5.w
1212[643c8479_00173006] shrm r30.y, 6, r30.y, r5.w
1213[66bc002e_402d602e] dp2acc.mixed.high r11.z, r11.z, r30.x, r11.y
1214[66bc003c_003c603d] dp2acc.mixed.low r15.x, r15.y, r30.x, r15.x
1215[43900048_1020007a] and.b r18.x, r30.z, c8.x
1216[643d0456_00173002] shrm r21.z, 2, r30.z, r5.w
1217[643d0457_00173004] shrm r21.w, 4, r30.z, r5.w
1218[66bc003d_403c603d] dp2acc.mixed.high r15.y, r15.y, r30.x, r15.x
1219[643d047a_00173006] shrm r30.z, 6, r30.z, r5.w
1220[43900049_1020007b] and.b r18.y, r30.w, c8.x
1221[643d845a_00173002] shrm r22.z, 2, r30.w, r5.w
1222[643d845f_00173004] shrm r23.w, 4, r30.w, r5.w
1223[643d847b_00173006] shrm r30.w, 6, r30.w, r5.w
1224[769f8018_00186019] (sy)dp2acc.mixed.low r6.x, r6.y, r15.w, r6.x
1225[200cc01f_0000001a] mov.u32u32 r7.w, r6.z
1226[669f800f_000f604c] dp2acc.mixed.low r3.w, r19.x, r15.w, r3.w
1227[66a38022_0022604c] dp2acc.mixed.low r8.z, r19.x, r17.w, r8.z
1228[669f8018_40186019] dp2acc.mixed.high r6.x, r6.y, r15.w, r6.x
1229[66a3802e_002e6019] dp2acc.mixed.low r11.z, r6.y, r17.w, r11.z
1230[669f800f_400f604c] dp2acc.mixed.high r3.w, r19.x, r15.w, r3.w
1231[66a3804c_4022604c] dp2acc.mixed.high r19.x, r19.x, r17.w, r8.z
1232[66a80018_0018601f] dp2acc.mixed.low r6.x, r7.w, r20.x, r6.x
1233[200cc01f_0000001a] mov.u32u32 r7.w, r6.z
1234[66a38019_402e6019] dp2acc.mixed.high r6.y, r6.y, r17.w, r11.z
1235[669f8016_00166060] dp2acc.mixed.low r5.z, r24.x, r15.w, r5.z
1236[66a3802a_002a6060] dp2acc.mixed.low r10.z, r24.x, r17.w, r10.z
1237[66a80018_4018601f] dp2acc.mixed.high r6.x, r7.w, r20.x, r6.x
1238[c006001f_04c400cb] ldg.a.u32 r7.w, g[r4.x+(r25.y<<2)], 4
1239[66a90019_0019601a] dp2acc.mixed.low r6.y, r6.z, r20.z, r6.y
1240[669f8016_40166060] dp2acc.mixed.high r5.z, r24.x, r15.w, r5.z
1241[66a38060_402a6060] dp2acc.mixed.high r24.x, r24.x, r17.w, r10.z
1242[c0060027_04c40061] ldg.a.u32 r9.w, g[r4.x+(r12.x<<2)], 4
1243[c006002b_04c400cd] ldg.a.u32 r10.w, g[r4.x+(r25.z<<2)], 4
1244[66a88018_0018601b] dp2acc.mixed.low r6.x, r6.w, r20.y, r6.x
1245[66a9001a_4019601a] dp2acc.mixed.high r6.z, r6.z, r20.z, r6.y
1246[66a80016_00166061] dp2acc.mixed.low r5.z, r24.y, r20.x, r5.z
1247[200cc019_0000001c] mov.u32u32 r6.y, r7.x
1248[66a88018_4018601b] dp2acc.mixed.high r6.x, r6.w, r20.y, r6.x
1249[66a9801a_001a601b] dp2acc.mixed.low r6.z, r6.w, r20.w, r6.z
1250[66a80016_40166061] dp2acc.mixed.high r5.z, r24.y, r20.x, r5.z
1251[66a8000f_000f604d] dp2acc.mixed.low r3.w, r19.y, r20.x, r3.w
1252[66ae0018_00186019] dp2acc.mixed.low r6.x, r6.y, r23.x, r6.x
1253[66a9801b_401a601b] dp2acc.mixed.high r6.w, r6.w, r20.w, r6.z
1254[66a88016_00166062] dp2acc.mixed.low r5.z, r24.z, r20.y, r5.z
1255[200cc019_0000001c] mov.u32u32 r6.y, r7.x
1256[66a8000f_400f604d] dp2acc.mixed.high r3.w, r19.y, r20.x, r3.w
1257[66bc801b_001b601c] dp2acc.mixed.low r6.w, r7.x, r30.y, r6.w
1258[66a88016_40166062] dp2acc.mixed.high r5.z, r24.z, r20.y, r5.z
1259[66ae0018_40186019] dp2acc.mixed.high r6.x, r6.y, r23.x, r6.x
1260[66a8800f_000f604e] dp2acc.mixed.low r3.w, r19.z, r20.y, r3.w
1261[66bc801c_401b601c] dp2acc.mixed.high r7.x, r7.x, r30.y, r6.w
1262[66ae0016_00166063] dp2acc.mixed.low r5.z, r24.w, r23.x, r5.z
1263[66a9004c_004c604d] dp2acc.mixed.low r19.x, r19.y, r20.z, r19.x
1264[66a8800f_400f604e] dp2acc.mixed.high r3.w, r19.z, r20.y, r3.w
1265[66a90060_00606061] dp2acc.mixed.low r24.x, r24.y, r20.z, r24.x
1266[66ae0016_40166063] dp2acc.mixed.high r5.z, r24.w, r23.x, r5.z
1267[66a9004d_404c604d] dp2acc.mixed.high r19.y, r19.y, r20.z, r19.x
1268[66ae000f_000f604f] dp2acc.mixed.low r3.w, r19.w, r23.x, r3.w
1269[66a90861_40606061] (nop1) dp2acc.mixed.high r24.y, r24.y, r20.z, r24.x
1270[66a9804d_004d604e] dp2acc.mixed.low r19.y, r19.z, r20.w, r19.y
1271[66ae000f_400f604f] dp2acc.mixed.high r3.w, r19.w, r23.x, r3.w
1272[66a98861_00616062] (nop1) dp2acc.mixed.low r24.y, r24.z, r20.w, r24.y
1273[66a9884e_404d604e] (nop1) dp2acc.mixed.high r19.z, r19.z, r20.w, r19.y
1274[66a98862_40616062] (nop1) dp2acc.mixed.high r24.z, r24.z, r20.w, r24.y
1275[66bc884e_004e604f] (nop1) dp2acc.mixed.low r19.z, r19.w, r30.y, r19.z
1276[66bc8862_00626063] (nop1) dp2acc.mixed.low r24.z, r24.w, r30.y, r24.z
1277[66bc884f_404e604f] (nop1) dp2acc.mixed.high r19.w, r19.w, r30.y, r19.z
1278[66bc8063_40626063] dp2acc.mixed.high r24.w, r24.w, r30.y, r24.z
1279[300cc01a_0000001f] (sy)mov.u32u32 r6.z, r7.w
1280[66a00016_0016602b] dp2acc.mixed.low r5.z, r10.w, r16.x, r5.z
1281[200cc019_0000002c] mov.u32u32 r6.y, r11.x
1282[66a0000f_000f6027] dp2acc.mixed.low r3.w, r9.w, r16.x, r3.w
1283[669f805b_005b601a] dp2acc.mixed.low r22.w, r6.z, r15.w, r22.w
1284[200cc01a_0000001f] mov.u32u32 r6.z, r7.w
1285[66a00016_4016602b] dp2acc.mixed.high r5.z, r10.w, r16.x, r5.z
1286[66a0000f_400f6027] dp2acc.mixed.high r3.w, r9.w, r16.x, r3.w
1287[66a4004f_004f6027] dp2acc.mixed.low r19.w, r9.w, r18.x, r19.w
1288[669f803f_405b601a] dp2acc.mixed.high r15.w, r6.z, r15.w, r22.w
1289[200cc01a_0000001f] mov.u32u32 r6.z, r7.w
1290[66aa0016_00166019] dp2acc.mixed.low r5.z, r6.y, r21.x, r5.z
1291[200cc019_0000002c] mov.u32u32 r6.y, r11.x
1292[66a8003f_003f6020] dp2acc.mixed.low r15.w, r8.x, r20.x, r15.w
1293[66a3803d_003d601a] dp2acc.mixed.low r15.y, r6.z, r17.w, r15.y
1294[200cc01a_0000001f] mov.u32u32 r6.z, r7.w
1295[66aa0016_40166019] dp2acc.mixed.high r5.z, r6.y, r21.x, r5.z
1296[66a80050_403f6020] dp2acc.mixed.high r20.x, r8.x, r20.x, r15.w
1297[66aa000f_000f6028] dp2acc.mixed.low r3.w, r10.x, r21.x, r3.w
1298[66a3801f_403d601a] dp2acc.mixed.high r7.w, r6.z, r17.w, r15.y
1299[c006003a_04c400cf] ldg.a.u32 r14.z, g[r4.x+(r25.w<<2)], 4
1300[c0060042_04c400d1] ldg.a.u32 r16.z, g[r4.x+(r26.x<<2)], 4
1301[c006004a_04c40063] ldg.a.u32 r18.z, g[r4.x+(r12.y<<2)], 4
1302[200cc01a_00000029] mov.u32u32 r6.z, r10.y
1303[66a88050_00506021] dp2acc.mixed.low r20.x, r8.y, r20.y, r20.x
1304[66aa000f_400f6028] dp2acc.mixed.high r3.w, r10.x, r21.x, r3.w
1305[66aa8016_0016602d] dp2acc.mixed.low r5.z, r11.y, r21.y, r5.z
1306[66a9001f_001f6020] dp2acc.mixed.low r7.w, r8.x, r20.z, r7.w
1307[66a88051_40506021] dp2acc.mixed.high r20.y, r8.y, r20.y, r20.x
1308[66aa800f_000f601a] dp2acc.mixed.low r3.w, r6.z, r21.y, r3.w
1309[200cc01a_00000029] mov.u32u32 r6.z, r10.y
1310[66aa8016_4016602d] dp2acc.mixed.high r5.z, r11.y, r21.y, r5.z
1311[66ae0051_00516022] dp2acc.mixed.low r20.y, r8.z, r23.x, r20.y
1312[66a90020_401f6020] dp2acc.mixed.high r8.x, r8.x, r20.z, r7.w
1313[66aa800f_400f601a] dp2acc.mixed.high r3.w, r6.z, r21.y, r3.w
1314[66a40063_0063602b] dp2acc.mixed.low r24.w, r10.w, r18.x, r24.w
1315[66ae005c_40516022] dp2acc.mixed.high r23.x, r8.z, r23.x, r20.y
1316[66ae8016_0016602e] dp2acc.mixed.low r5.z, r11.z, r23.y, r5.z
1317[66a98020_00206021] dp2acc.mixed.low r8.x, r8.y, r20.w, r8.x
1318[66ae800f_000f602a] dp2acc.mixed.low r3.w, r10.z, r23.y, r3.w
1319[66a40027_404f6027] dp2acc.mixed.high r9.w, r9.w, r18.x, r19.w
1320[c006004e_04c400d3] ldg.a.u32 r19.z, g[r4.x+(r26.y<<2)], 4
1321[66a4002b_4063602b] dp2acc.mixed.high r10.w, r10.w, r18.x, r24.w
1322[66ae8016_4016602e] dp2acc.mixed.high r5.z, r11.z, r23.y, r5.z
1323[66a98021_40206021] dp2acc.mixed.high r8.y, r8.y, r20.w, r8.x
1324[66ae800f_400f602a] dp2acc.mixed.high r3.w, r10.z, r23.y, r3.w
1325[66ab0027_00276028] dp2acc.mixed.low r9.w, r10.x, r21.z, r9.w
1326[66ab002b_002b602c] dp2acc.mixed.low r10.w, r11.x, r21.z, r10.w
1327[66bc8821_00216022] (nop1) dp2acc.mixed.low r8.y, r8.z, r30.y, r8.y
1328[66ab0028_40276028] dp2acc.mixed.high r10.x, r10.x, r21.z, r9.w
1329[66ab002c_402b602c] dp2acc.mixed.high r11.x, r11.x, r21.z, r10.w
1330[66bc8822_40216022] (nop1) dp2acc.mixed.high r8.z, r8.z, r30.y, r8.y
1331[66ab8028_00286029] dp2acc.mixed.low r10.x, r10.y, r21.w, r10.x
1332[66ab802c_002ce02d] (nop2) dp2acc.mixed.low r11.x, r11.y, r21.w, r11.x
1333[66ab8029_40286029] dp2acc.mixed.high r10.y, r10.y, r21.w, r10.x
1334[66ab802d_402ce02d] (nop2) dp2acc.mixed.high r11.y, r11.y, r21.w, r11.x
1335[66bd0029_0029602a] dp2acc.mixed.low r10.y, r10.z, r30.z, r10.y
1336[66bd002d_002de02e] (nop2) dp2acc.mixed.low r11.y, r11.z, r30.z, r11.y
1337[66bd002a_4029602a] dp2acc.mixed.high r10.z, r10.z, r30.z, r10.y
1338[66bd002e_402d602e] dp2acc.mixed.high r11.z, r11.z, r30.z, r11.y
1339[300cc019_0000003a] (sy)mov.u32u32 r6.y, r14.z
1340[200cc01a_00000045] mov.u32u32 r6.z, r17.y
1341[66a08016_0016604e] dp2acc.mixed.low r5.z, r19.z, r16.y, r5.z
1342[66a0800f_000f604a] dp2acc.mixed.low r3.w, r18.z, r16.y, r3.w
1343[66a00018_00186019] dp2acc.mixed.low r6.x, r6.y, r16.x, r6.x
1344[200cc019_0000003a] mov.u32u32 r6.y, r14.z
1345[66a4802a_002a604a] dp2acc.mixed.low r10.z, r18.z, r18.y, r10.z
1346[66a4802e_002e604e] dp2acc.mixed.low r11.z, r19.z, r18.y, r11.z
1347[66a08016_4016604e] dp2acc.mixed.high r5.z, r19.z, r16.y, r5.z
1348[66a4001c_001c6019] dp2acc.mixed.low r7.x, r6.y, r18.x, r7.x
1349[200cc019_0000003a] mov.u32u32 r6.y, r14.z
1350[66a0800f_400f604a] dp2acc.mixed.high r3.w, r18.z, r16.y, r3.w
1351[66a4804e_402e604e] dp2acc.mixed.high r19.z, r19.z, r18.y, r11.z
1352[66a4804a_402a604a] dp2acc.mixed.high r18.z, r18.z, r18.y, r10.z
1353[66a00018_40186019] dp2acc.mixed.high r6.x, r6.y, r16.x, r6.x
1354[200cc019_0000003a] mov.u32u32 r6.y, r14.z
1355[66ac0016_0016604f] dp2acc.mixed.low r5.z, r19.w, r22.x, r5.z
1356[66ac000f_000f604b] dp2acc.mixed.low r3.w, r18.w, r22.x, r3.w
1357[66aa0018_0018603b] dp2acc.mixed.low r6.x, r14.w, r21.x, r6.x
1358[66a4003a_401c6019] dp2acc.mixed.high r14.z, r6.y, r18.x, r7.x
1359[200cc019_00000042] mov.u32u32 r6.y, r16.z
1360[66ad004e_004e604f] dp2acc.mixed.low r19.z, r19.w, r22.z, r19.z
1361[66aa0018_4018603b] dp2acc.mixed.high r6.x, r14.w, r21.x, r6.x
1362[66ab003a_003a603b] dp2acc.mixed.low r14.z, r14.w, r21.z, r14.z
1363[66a0005c_005c6019] dp2acc.mixed.low r23.x, r6.y, r16.x, r23.x
1364[200cc019_00000042] mov.u32u32 r6.y, r16.z
1365[66aa8018_0018603c] dp2acc.mixed.low r6.x, r15.x, r21.y, r6.x
1366[66ab003b_403a603b] dp2acc.mixed.high r14.w, r14.w, r21.z, r14.z
1367[66ad004a_004a604b] dp2acc.mixed.low r18.z, r18.w, r22.z, r18.z
1368[66a00040_405c6019] dp2acc.mixed.high r16.x, r6.y, r16.x, r23.x
1369[66aa8018_4018603c] dp2acc.mixed.high r6.x, r15.x, r21.y, r6.x
1370[200cc019_00000042] mov.u32u32 r6.y, r16.z
1371[66ab803b_003b603c] dp2acc.mixed.low r14.w, r15.x, r21.w, r14.w
1372[66aa0040_00406043] dp2acc.mixed.low r16.x, r16.w, r21.x, r16.x
1373[66ae8018_0018603d] dp2acc.mixed.low r6.x, r15.y, r23.y, r6.x
1374[66a40022_00226019] dp2acc.mixed.low r8.z, r6.y, r18.x, r8.z
1375[200cc019_00000042] mov.u32u32 r6.y, r16.z
1376[66aa0054_40406043] dp2acc.mixed.high r21.x, r16.w, r21.x, r16.x
1377[66ae8018_4018603d] dp2acc.mixed.high r6.x, r15.y, r23.y, r6.x
1378[66ab803c_403b603c] dp2acc.mixed.high r15.x, r15.x, r21.w, r14.w
1379[66a40042_40226019] dp2acc.mixed.high r16.z, r6.y, r18.x, r8.z
1380[66aa8054_00546044] dp2acc.mixed.low r21.x, r17.x, r21.y, r21.x
1381[66ac0016_4016604f] dp2acc.mixed.high r5.z, r19.w, r22.x, r5.z
1382[66bd003c_003c603d] dp2acc.mixed.low r15.x, r15.y, r30.z, r15.x
1383[66ab0042_00426043] dp2acc.mixed.low r16.z, r16.w, r21.z, r16.z
1384[66aa8055_40546044] dp2acc.mixed.high r21.y, r17.x, r21.y, r21.x
1385[66ac000f_400f604b] dp2acc.mixed.high r3.w, r18.w, r22.x, r3.w
1386[66bd003d_403c603d] dp2acc.mixed.high r15.y, r15.y, r30.z, r15.x
1387[66ab0043_40426043] dp2acc.mixed.high r16.w, r16.w, r21.z, r16.z
1388[66ae8055_0055601a] dp2acc.mixed.low r21.y, r6.z, r23.y, r21.y
1389[200cc01a_00000045] mov.u32u32 r6.z, r17.y
1390[66ad004f_404e604f] dp2acc.mixed.high r19.w, r19.w, r22.z, r19.z
1391[66ab8043_00436044] dp2acc.mixed.low r16.w, r17.x, r21.w, r16.w
1392[66ad004b_404a604b] dp2acc.mixed.high r18.w, r18.w, r22.z, r18.z
1393[66ae805d_4055601a] dp2acc.mixed.high r23.y, r6.z, r23.y, r21.y
1394[c0060052_04c400d5] ldg.a.u32 r20.z, g[r4.x+(r26.z<<2)], 4
1395[c0060060_04c400d7] ldg.a.u32 r24.x, g[r4.x+(r26.w<<2)], 4
1396[c0060064_04c5003b] ldg.a.u32 r25.x, g[r5.x+(r7.y<<2)], 4
1397[00001000_00000000] (ss)nop
1398[c0060068_04c5003d] ldg.a.u32 r26.x, g[r5.x+(r7.z<<2)], 4
1399[66ac8016_00166050] dp2acc.mixed.low r5.z, r20.x, r22.y, r5.z
1400[66ab8044_40436044] dp2acc.mixed.high r17.x, r17.x, r21.w, r16.w
1401[66ac800f_000f604c] dp2acc.mixed.low r3.w, r19.x, r22.y, r3.w
1402[66af804f_004f6050] dp2acc.mixed.low r19.w, r20.x, r23.w, r19.w
1403[66af804b_004b604c] dp2acc.mixed.low r18.w, r19.x, r23.w, r18.w
1404[66bd0044_00446045] dp2acc.mixed.low r17.x, r17.y, r30.z, r17.x
1405[66ac8016_40166050] dp2acc.mixed.high r5.z, r20.x, r22.y, r5.z
1406[66ac800f_400f604c] dp2acc.mixed.high r3.w, r19.x, r22.y, r3.w
1407[66af8050_404f6050] dp2acc.mixed.high r20.x, r20.x, r23.w, r19.w
1408[66bd0045_40446045] dp2acc.mixed.high r17.y, r17.y, r30.z, r17.x
1409[66af804c_404b604c] dp2acc.mixed.high r19.x, r19.x, r23.w, r18.w
1410[66af0016_00166051] dp2acc.mixed.low r5.z, r20.y, r23.z, r5.z
1411[66af000f_000f604d] dp2acc.mixed.low r3.w, r19.y, r23.z, r3.w
1412[66bd8050_00506051] dp2acc.mixed.low r20.x, r20.y, r30.w, r20.x
1413[66bd804c_004c604d] dp2acc.mixed.low r19.x, r19.y, r30.w, r19.x
1414[66af0016_40166051] dp2acc.mixed.high r5.z, r20.y, r23.z, r5.z
1415[66af000f_400f604d] dp2acc.mixed.high r3.w, r19.y, r23.z, r3.w
1416[66bd8051_40506051] dp2acc.mixed.high r20.y, r20.y, r30.w, r20.x
1417[66bd804d_404c604d] dp2acc.mixed.high r19.y, r19.y, r30.w, r19.x
1418[76a08018_00186052] (sy)dp2acc.mixed.low r6.x, r20.z, r16.y, r6.x
1419[66a4803d_003d6052] dp2acc.mixed.low r15.y, r20.z, r18.y, r15.y
1420[66a0805d_005d6060] dp2acc.mixed.low r23.y, r24.x, r16.y, r23.y
1421[66a48045_00456060] dp2acc.mixed.low r17.y, r24.x, r18.y, r17.y
1422[66a08018_40186052] dp2acc.mixed.high r6.x, r20.z, r16.y, r6.x
1423[66a48052_403d6052] dp2acc.mixed.high r20.z, r20.z, r18.y, r15.y
1424[66a08041_405d6060] dp2acc.mixed.high r16.y, r24.x, r16.y, r23.y
1425[66a48060_40456060] dp2acc.mixed.high r24.x, r24.x, r18.y, r17.y
1426[66ac0018_00186053] dp2acc.mixed.low r6.x, r20.w, r22.x, r6.x
1427[66ad0052_00526053] dp2acc.mixed.low r20.z, r20.w, r22.z, r20.z
1428[66ac0041_00416061] dp2acc.mixed.low r16.y, r24.y, r22.x, r16.y
1429[66ad0060_00606061] dp2acc.mixed.low r24.x, r24.y, r22.z, r24.x
1430[66ac0018_40186053] dp2acc.mixed.high r6.x, r20.w, r22.x, r6.x
1431[66ad0053_40526053] dp2acc.mixed.high r20.w, r20.w, r22.z, r20.z
1432[66ac0058_40416061] dp2acc.mixed.high r22.x, r24.y, r22.x, r16.y
1433[66ad0061_40606061] dp2acc.mixed.high r24.y, r24.y, r22.z, r24.x
1434[66ac8018_00186054] dp2acc.mixed.low r6.x, r21.x, r22.y, r6.x
1435[66af8053_00536054] dp2acc.mixed.low r20.w, r21.x, r23.w, r20.w
1436[66ac8058_00586062] dp2acc.mixed.low r22.x, r24.z, r22.y, r22.x
1437[66af8061_00616062] dp2acc.mixed.low r24.y, r24.z, r23.w, r24.y
1438[66ac8018_40186054] dp2acc.mixed.high r6.x, r21.x, r22.y, r6.x
1439[66af8054_40536054] dp2acc.mixed.high r21.x, r21.x, r23.w, r20.w
1440[66ac8059_40586062] dp2acc.mixed.high r22.y, r24.z, r22.y, r22.x
1441[66af8062_40616062] dp2acc.mixed.high r24.z, r24.z, r23.w, r24.y
1442[66af0018_00186055] dp2acc.mixed.low r6.x, r21.y, r23.z, r6.x
1443[66bd8054_00546055] dp2acc.mixed.low r21.x, r21.y, r30.w, r21.x
1444[66af0059_00596063] dp2acc.mixed.low r22.y, r24.w, r23.z, r22.y
1445[66bd8062_00626063] dp2acc.mixed.low r24.z, r24.w, r30.w, r24.z
1446[66af0018_40186055] dp2acc.mixed.high r6.x, r21.y, r23.z, r6.x
1447[66bd8055_40546055] dp2acc.mixed.high r21.y, r21.y, r30.w, r21.x
1448[66af005e_40596063] dp2acc.mixed.high r23.z, r24.w, r23.z, r22.y
1449[66bd8063_40626063] dp2acc.mixed.high r24.w, r24.w, r30.w, r24.z
1450[c0060078_04c40065] ldg.a.u32 r30.x, g[r4.x+(r12.z<<2)], 4
1451[c0060019_04c400d9] ldg.a.u32 r6.y, g[r4.x+(r27.x<<2)], 4
1452[c006001d_04c400db] ldg.a.u32 r7.y, g[r4.x+(r27.y<<2)], 4
1453[c0060021_04c400dd] ldg.a.u32 r8.y, g[r4.x+(r27.z<<2)], 4
1454[c006003a_04c40067] ldg.a.u32 r14.z, g[r4.x+(r12.w<<2)], 4
1455[43900027_10200064] and.b r9.w, r25.x, c8.x
1456[6432042b_00173002] shrm r10.w, 2, r25.x, r5.w
1457[4390002d_10200068] and.b r11.y, r26.x, c8.x
1458[64340431_00173002] shrm r12.y, 2, r26.x, r5.w
1459[6432042c_00173004] shrm r11.x, 4, r25.x, r5.w
1460[64341432_00173004] (ss)shrm r12.z, 4, r26.x, r5.w
1461[64320464_00173006] shrm r25.x, 6, r25.x, r5.w
1462[64340468_00173006] shrm r26.x, 6, r26.x, r5.w
1463[43900028_10200065] and.b r10.x, r25.y, c8.x
1464[4390002e_10200069] and.b r11.z, r26.y, c8.x
1465[6432843e_00173002] shrm r15.z, 2, r25.y, r5.w
1466[64348440_00173002] shrm r16.x, 2, r26.y, r5.w
1467[6432843f_00173004] shrm r15.w, 4, r25.y, r5.w
1468[64348441_00173004] shrm r16.y, 4, r26.y, r5.w
1469[64328465_00173006] shrm r25.y, 6, r25.y, r5.w
1470[64348469_00173006] shrm r26.y, 6, r26.y, r5.w
1471[43900029_10200066] and.b r10.y, r25.z, c8.x
1472[4390002f_1020006a] and.b r11.w, r26.z, c8.x
1473[64330442_00173002] shrm r16.z, 2, r25.z, r5.w
1474[64350444_00173002] shrm r17.x, 2, r26.z, r5.w
1475[64330443_00173004] shrm r16.w, 4, r25.z, r5.w
1476[64350445_00173004] shrm r17.y, 4, r26.z, r5.w
1477[64330466_00173006] shrm r25.z, 6, r25.z, r5.w
1478[6435046a_00173006] shrm r26.z, 6, r26.z, r5.w
1479[4390002a_10200067] and.b r10.z, r25.w, c8.x
1480[43900030_1020006b] and.b r12.x, r26.w, c8.x
1481[64338446_00173002] shrm r17.z, 2, r25.w, r5.w
1482[64358448_00173002] shrm r18.x, 2, r26.w, r5.w
1483[64338447_00173004] shrm r17.w, 4, r25.w, r5.w
1484[64358449_00173004] shrm r18.y, 4, r26.w, r5.w
1485[64338467_00173006] shrm r25.w, 6, r25.w, r5.w
1486[6435846b_00173006] shrm r26.w, 6, r26.w, r5.w
1487[7693800f_000f6078] (sy)dp2acc.mixed.low r3.w, r30.x, r9.w, r3.w
1488[200cc014_00000079] mov.u32u32 r5.x, r30.y
1489[6696804d_004d6078] dp2acc.mixed.low r19.y, r30.x, r11.y, r19.y
1490[66938016_00166019] dp2acc.mixed.low r5.z, r6.y, r9.w, r5.z
1491[6693800f_400f6078] dp2acc.mixed.high r3.w, r30.x, r9.w, r3.w
1492[66938018_0018601d] dp2acc.mixed.low r6.x, r7.y, r9.w, r6.x
1493[66968078_404d6078] dp2acc.mixed.high r30.x, r30.x, r11.y, r19.y
1494[c006004a_04c400df] ldg.a.u32 r18.z, g[r4.x+(r27.w<<2)], 4
1495[66938016_40166019] dp2acc.mixed.high r5.z, r6.y, r9.w, r5.z
1496[6695800f_000f6014] dp2acc.mixed.low r3.w, r5.x, r10.w, r3.w
1497[200cc014_00000079] mov.u32u32 r5.x, r30.y
1498[66938018_4018601d] dp2acc.mixed.high r6.x, r7.y, r9.w, r6.x
1499[6693805e_005e6021] dp2acc.mixed.low r23.z, r8.y, r9.w, r23.z
1500[66988078_00786079] dp2acc.mixed.low r30.x, r30.y, r12.y, r30.x
1501[6695800f_400f6014] dp2acc.mixed.high r3.w, r5.x, r10.w, r3.w
1502[200cc014_00000019] mov.u32u32 r5.x, r6.y
1503[66938027_405e6021] dp2acc.mixed.high r9.w, r8.y, r9.w, r23.z
1504[66988079_40786079] dp2acc.mixed.high r30.y, r30.y, r12.y, r30.x
1505[66958016_0016601a] dp2acc.mixed.low r5.z, r6.z, r10.w, r5.z
1506[66968051_00516014] dp2acc.mixed.low r20.y, r5.x, r11.y, r20.y
1507[200cc014_00000019] mov.u32u32 r5.x, r6.y
1508[6696000f_000f607a] dp2acc.mixed.low r3.w, r30.z, r11.x, r3.w
1509[66990079_0079607a] dp2acc.mixed.low r30.y, r30.z, r12.z, r30.y
1510[66958018_0018601e] dp2acc.mixed.low r6.x, r7.z, r10.w, r6.x
1511[66968019_40516014] dp2acc.mixed.high r6.y, r5.x, r11.y, r20.y
1512[c006004e_04c400e1] ldg.a.u32 r19.z, g[r4.x+(r28.x<<2)], 4
1513[200cc014_0000001d] mov.u32u32 r5.x, r7.y
1514[66958016_4016601a] dp2acc.mixed.high r5.z, r6.z, r10.w, r5.z
1515[6696000f_400f607a] dp2acc.mixed.high r3.w, r30.z, r11.x, r3.w
1516[6699007a_4079607a] dp2acc.mixed.high r30.z, r30.z, r12.z, r30.y
1517[66968055_00556014] dp2acc.mixed.low r21.y, r5.x, r11.y, r21.y
1518[200cc014_0000001d] mov.u32u32 r5.x, r7.y
1519[66958027_00276022] dp2acc.mixed.low r9.w, r8.z, r10.w, r9.w
1520[66958018_4018601e] dp2acc.mixed.high r6.x, r7.z, r10.w, r6.x
1521[66960016_0016601b] dp2acc.mixed.low r5.z, r6.w, r11.x, r5.z
1522[6696801d_40556014] dp2acc.mixed.high r7.y, r5.x, r11.y, r21.y
1523[c0060052_04c400e3] ldg.a.u32 r20.z, g[r4.x+(r28.y<<2)], 4
1524[c0060056_04c40069] ldg.a.u32 r21.z, g[r4.x+(r13.x<<2)], 4
1525[c006005a_04c400e5] ldg.a.u32 r22.z, g[r4.x+(r28.z<<2)], 4
1526[c006005e_04c400e7] ldg.a.u32 r23.z, g[r4.x+(r28.w<<2)], 4
1527[00001000_00000000] (ss)nop
1528[c006006c_04c400e9] ldg.a.u32 r27.x, g[r4.x+(r29.x<<2)], 4
1529[c0060070_04c4006b] ldg.a.u32 r28.x, g[r4.x+(r13.y<<2)], 4
1530[66b2000f_000f607b] dp2acc.mixed.low r3.w, r30.w, r25.x, r3.w
1531[66b4007a_007a607b] dp2acc.mixed.low r30.z, r30.w, r26.x, r30.z
1532[200cc015_0000001c] mov.u32u32 r5.y, r7.x
1533[66960018_0018601f] dp2acc.mixed.low r6.x, r7.w, r11.x, r6.x
1534[6695802b_40276022] dp2acc.mixed.high r10.w, r8.z, r10.w, r9.w
1535[66960016_4016601b] dp2acc.mixed.high r5.z, r6.w, r11.x, r5.z
1536[66b2000f_400f607b] dp2acc.mixed.high r3.w, r30.w, r25.x, r3.w
1537[66b4007b_407a607b] dp2acc.mixed.high r30.w, r30.w, r26.x, r30.z
1538[66960018_4018601f] dp2acc.mixed.high r6.x, r7.w, r11.x, r6.x
1539[6696002b_002b6023] dp2acc.mixed.low r10.w, r8.w, r11.x, r10.w
1540[66b20016_00166015] dp2acc.mixed.low r5.z, r5.y, r25.x, r5.z
1541[6694000f_000f603a] dp2acc.mixed.low r3.w, r14.z, r10.x, r3.w
1542[6697007b_007b603a] dp2acc.mixed.low r30.w, r14.z, r11.z, r30.w
1543[200cc015_00000020] mov.u32u32 r5.y, r8.x
1544[66988019_0019601a] dp2acc.mixed.low r6.y, r6.z, r12.y, r6.y
1545[6696002c_402b6023] dp2acc.mixed.high r11.x, r8.w, r11.x, r10.w
1546[6694000f_400f603a] dp2acc.mixed.high r3.w, r14.z, r10.x, r3.w
1547[66b20018_00186015] dp2acc.mixed.low r6.x, r5.y, r25.x, r6.x
1548[6697003a_407b603a] dp2acc.mixed.high r14.z, r14.z, r11.z, r30.w
1549[c0060078_04c400eb] ldg.a.u32 r30.x, g[r4.x+(r29.y<<2)], 4
1550[200cc015_00000024] mov.u32u32 r5.y, r9.x
1551[6698801a_4019601a] dp2acc.mixed.high r6.z, r6.z, r12.y, r6.y
1552[669f000f_000f603b] dp2acc.mixed.low r3.w, r14.w, r15.z, r3.w
1553[66a0003a_003a603b] dp2acc.mixed.low r14.z, r14.w, r16.x, r14.z
1554[66b2002c_002c6015] dp2acc.mixed.low r11.x, r5.y, r25.x, r11.x
1555[200cc015_0000001c] mov.u32u32 r5.y, r7.x
1556[200cc014_00000021] mov.u32u32 r5.x, r8.y
1557[6699001a_001a601b] dp2acc.mixed.low r6.z, r6.w, r12.z, r6.z
1558[669f000f_400f603b] dp2acc.mixed.high r3.w, r14.w, r15.z, r3.w
1559[66b20016_40166015] dp2acc.mixed.high r5.z, r5.y, r25.x, r5.z
1560[66a0003b_403a603b] dp2acc.mixed.high r14.w, r14.w, r16.x, r14.z
1561[200cc015_00000020] mov.u32u32 r5.y, r8.x
1562[66968063_00636014] dp2acc.mixed.low r24.w, r5.x, r11.y, r24.w
1563[6699001b_401a601b] dp2acc.mixed.high r6.w, r6.w, r12.z, r6.z
1564[669f800f_000f603c] dp2acc.mixed.low r3.w, r15.x, r15.w, r3.w
1565[66a0803b_003b603c] dp2acc.mixed.low r14.w, r15.x, r16.y, r14.w
1566[66b20018_40186015] dp2acc.mixed.high r6.x, r5.y, r25.x, r6.x
1567[200cc014_00000021] mov.u32u32 r5.x, r8.y
1568[200cc015_00000024] mov.u32u32 r5.y, r9.x
1569[6698801d_001d601e] dp2acc.mixed.low r7.y, r7.z, r12.y, r7.y
1570[66b4001b_001b601c] dp2acc.mixed.low r6.w, r7.x, r26.x, r6.w
1571[669f800f_400f603c] dp2acc.mixed.high r3.w, r15.x, r15.w, r3.w
1572[66968021_40636014] dp2acc.mixed.high r8.y, r5.x, r11.y, r24.w
1573[66b20064_402c6015] dp2acc.mixed.high r25.x, r5.y, r25.x, r11.x
1574[66a0803c_403b603c] dp2acc.mixed.high r15.x, r15.x, r16.y, r14.w
1575[200cc014_0000003d] mov.u32u32 r5.x, r15.y
1576[6698801e_401d601e] dp2acc.mixed.high r7.z, r7.z, r12.y, r7.y
1577[66b4001c_401b601c] dp2acc.mixed.high r7.x, r7.x, r26.x, r6.w
1578[66b4803c_003c603d] dp2acc.mixed.low r15.x, r15.y, r26.y, r15.x
1579[66b2800f_000f6014] dp2acc.mixed.low r3.w, r5.x, r25.y, r3.w
1580[200cc014_0000003d] mov.u32u32 r5.x, r15.y
1581[6699001e_001e601f] dp2acc.mixed.low r7.z, r7.w, r12.z, r7.z
1582[66b4803d_403c603d] dp2acc.mixed.high r15.y, r15.y, r26.y, r15.x
1583[66988021_00216022] dp2acc.mixed.low r8.y, r8.z, r12.y, r8.y
1584[66b2800f_400f6014] dp2acc.mixed.high r3.w, r5.x, r25.y, r3.w
1585[6699081f_401e601f] (nop1) dp2acc.mixed.high r7.w, r7.w, r12.z, r7.z
1586[66988822_40216022] (nop1) dp2acc.mixed.high r8.z, r8.z, r12.y, r8.y
1587[66b4081f_001f6020] (nop1) dp2acc.mixed.low r7.w, r8.x, r26.x, r7.w
1588[66990822_00226023] (nop1) dp2acc.mixed.low r8.z, r8.w, r12.z, r8.z
1589[66b40820_401f6020] (nop1) dp2acc.mixed.high r8.x, r8.x, r26.x, r7.w
1590[66990823_4022e023] (nop3) dp2acc.mixed.high r8.w, r8.w, r12.z, r8.z
1591[66b40823_0023e024] (nop3) dp2acc.mixed.low r8.w, r9.x, r26.x, r8.w
1592[66b40024_40236024] dp2acc.mixed.high r9.x, r9.x, r26.x, r8.w
1593[300cc015_0000004a] (sy)mov.u32u32 r5.y, r18.z
1594[6697803d_003d6056] dp2acc.mixed.low r15.y, r21.z, r11.w, r15.y
1595[6694800f_000f6056] dp2acc.mixed.low r3.w, r21.z, r10.y, r3.w
1596[200cc014_00000055] mov.u32u32 r5.x, r21.y
1597[66940016_00166015] dp2acc.mixed.low r5.z, r5.y, r10.x, r5.z
1598[200cc015_0000004a] mov.u32u32 r5.y, r18.z
1599[6694800f_400f6056] dp2acc.mixed.high r3.w, r21.z, r10.y, r3.w
1600[66978856_403d6056] (nop1) dp2acc.mixed.high r21.z, r21.z, r11.w, r15.y
1601[6697001c_001c6015] dp2acc.mixed.low r7.x, r5.y, r11.z, r7.x
1602[200cc015_0000004a] mov.u32u32 r5.y, r18.z
1603[66a1000f_000f6057] dp2acc.mixed.low r3.w, r21.w, r16.z, r3.w
1604[66a20856_00566057] (nop1) dp2acc.mixed.low r21.z, r21.w, r17.x, r21.z
1605[66940016_40166015] dp2acc.mixed.high r5.z, r5.y, r10.x, r5.z
1606[200cc015_0000004a] mov.u32u32 r5.y, r18.z
1607[66a1000f_400f6057] dp2acc.mixed.high r3.w, r21.w, r16.z, r3.w
1608[66a20057_40566057] dp2acc.mixed.high r21.w, r21.w, r17.x, r21.z
1609[669f0016_0016604b] dp2acc.mixed.low r5.z, r18.w, r15.z, r5.z
1610[6697004a_401c6015] dp2acc.mixed.high r18.z, r5.y, r11.z, r7.x
1611[200cc015_0000004e] mov.u32u32 r5.y, r19.z
1612[66a1800f_000f6058] dp2acc.mixed.low r3.w, r22.x, r16.w, r3.w
1613[66a28057_00576058] dp2acc.mixed.low r21.w, r22.x, r17.y, r21.w
1614[669f0016_4016604b] dp2acc.mixed.high r5.z, r18.w, r15.z, r5.z
1615[66940018_00186015] dp2acc.mixed.low r6.x, r5.y, r10.x, r6.x
1616[200cc015_0000004e] mov.u32u32 r5.y, r19.z
1617[66a1800f_400f6058] dp2acc.mixed.high r3.w, r22.x, r16.w, r3.w
1618[66a28058_40576058] dp2acc.mixed.high r22.x, r22.x, r17.y, r21.w
1619[669f8016_0016604c] dp2acc.mixed.low r5.z, r19.x, r15.w, r5.z
1620[66970020_00206015] dp2acc.mixed.low r8.x, r5.y, r11.z, r8.x
1621[200cc015_0000004e] mov.u32u32 r5.y, r19.z
1622[66b3000f_000f6059] dp2acc.mixed.low r3.w, r22.y, r25.z, r3.w
1623[66b50058_00586059] dp2acc.mixed.low r22.x, r22.y, r26.z, r22.x
1624[669f8016_4016604c] dp2acc.mixed.high r5.z, r19.x, r15.w, r5.z
1625[66940018_40186015] dp2acc.mixed.high r6.x, r5.y, r10.x, r6.x
1626[200cc015_0000004e] mov.u32u32 r5.y, r19.z
1627[66b3000f_400f6059] dp2acc.mixed.high r3.w, r22.y, r25.z, r3.w
1628[66b50059_40586059] dp2acc.mixed.high r22.y, r22.y, r26.z, r22.x
1629[669f0018_0018604f] dp2acc.mixed.low r6.x, r19.w, r15.z, r6.x
1630[6697004e_40206015] dp2acc.mixed.high r19.z, r5.y, r11.z, r8.x
1631[200cc015_00000052] mov.u32u32 r5.y, r20.z
1632[6695000f_000f6070] dp2acc.mixed.low r3.w, r28.x, r10.z, r3.w
1633[66980059_00596070] dp2acc.mixed.low r22.y, r28.x, r12.x, r22.y
1634[669f0018_4018604f] dp2acc.mixed.high r6.x, r19.w, r15.z, r6.x
1635[66940064_00646015] dp2acc.mixed.low r25.x, r5.y, r10.x, r25.x
1636[200cc015_00000052] mov.u32u32 r5.y, r20.z
1637[6695000f_400f6070] dp2acc.mixed.high r3.w, r28.x, r10.z, r3.w
1638[66980070_40596070] dp2acc.mixed.high r28.x, r28.x, r12.x, r22.y
1639[669f8018_00186050] dp2acc.mixed.low r6.x, r20.x, r15.w, r6.x
1640[66940028_40646015] dp2acc.mixed.high r10.x, r5.y, r10.x, r25.x
1641[66a3000f_000f6071] dp2acc.mixed.low r3.w, r28.y, r17.z, r3.w
1642[66a40070_00706071] dp2acc.mixed.low r28.x, r28.y, r18.x, r28.x
1643[669f8018_40186050] dp2acc.mixed.high r6.x, r20.x, r15.w, r6.x
1644[669f0028_00286053] dp2acc.mixed.low r10.x, r20.w, r15.z, r10.x
1645[66a3000f_400f6071] dp2acc.mixed.high r3.w, r28.y, r17.z, r3.w
1646[66a40071_40706071] dp2acc.mixed.high r28.y, r28.y, r18.x, r28.x
1647[66b28016_0016604d] dp2acc.mixed.low r5.z, r19.y, r25.y, r5.z
1648[669f003e_40286053] dp2acc.mixed.high r15.z, r20.w, r15.z, r10.x
1649[66b28018_00186051] dp2acc.mixed.low r6.x, r20.y, r25.y, r6.x
1650[66a3800f_000f6072] dp2acc.mixed.low r3.w, r28.z, r17.w, r3.w
1651[66a48071_00716072] dp2acc.mixed.low r28.y, r28.z, r18.y, r28.y
1652[669f803e_003e6054] dp2acc.mixed.low r15.z, r21.x, r15.w, r15.z
1653[66b28016_4016604d] dp2acc.mixed.high r5.z, r19.y, r25.y, r5.z
1654[66b28018_40186051] dp2acc.mixed.high r6.x, r20.y, r25.y, r6.x
1655[66a3800f_400f6072] dp2acc.mixed.high r3.w, r28.z, r17.w, r3.w
1656[669f803f_403e6054] dp2acc.mixed.high r15.w, r21.x, r15.w, r15.z
1657[66a48072_40716072] dp2acc.mixed.high r28.z, r28.z, r18.y, r28.y
1658[66948016_0016605a] dp2acc.mixed.low r5.z, r22.z, r10.y, r5.z
1659[66948018_0018605e] dp2acc.mixed.low r6.x, r23.z, r10.y, r6.x
1660[66b2803f_003f6014] dp2acc.mixed.low r15.w, r5.x, r25.y, r15.w
1661[200cc014_00000055] mov.u32u32 r5.x, r21.y
1662[66b58072_00726073] dp2acc.mixed.low r28.z, r28.w, r26.w, r28.z
1663[66948016_4016605a] dp2acc.mixed.high r5.z, r22.z, r10.y, r5.z
1664[66948018_4018605e] dp2acc.mixed.high r6.x, r23.z, r10.y, r6.x
1665[66b28065_403f6014] dp2acc.mixed.high r25.y, r5.x, r25.y, r15.w
1666[200cc014_00000073] mov.u32u32 r5.x, r28.w
1667[66a10016_0016605b] dp2acc.mixed.low r5.z, r22.w, r16.z, r5.z
1668[66a10018_0018605f] dp2acc.mixed.low r6.x, r23.w, r16.z, r6.x
1669[200cc015_00000052] mov.u32u32 r5.y, r20.z
1670[66b3800f_000f6014] dp2acc.mixed.low r3.w, r5.x, r25.w, r3.w
1671[200cc014_00000073] mov.u32u32 r5.x, r28.w
1672[66b58073_40726073] dp2acc.mixed.high r28.w, r28.w, r26.w, r28.z
1673[66a10016_4016605b] dp2acc.mixed.high r5.z, r22.w, r16.z, r5.z
1674[66a10018_4018605f] dp2acc.mixed.high r6.x, r23.w, r16.z, r6.x
1675[66b3800f_400f6014] dp2acc.mixed.high r3.w, r5.x, r25.w, r3.w
1676[42500073_00cd0073] sub.u r28.w, r28.w, r51.y
1677[66a18016_0016605c] dp2acc.mixed.low r5.z, r23.x, r16.w, r5.z
1678[66a18018_00186060] dp2acc.mixed.low r6.x, r24.x, r16.w, r6.x
1679[4250000f_00cd000f] sub.u r3.w, r3.w, r51.y
1680[20144073_00000073] cov.s32f32 r28.w, r28.w
1681[66a18016_4016605c] dp2acc.mixed.high r5.z, r23.x, r16.w, r5.z
1682[66a18018_40186060] dp2acc.mixed.high r6.x, r24.x, r16.w, r6.x
1683[2014400f_0000000f] cov.s32f32 r3.w, r3.w
1684[63bf000a_000a0073] mad.f32 r2.z, r28.w, r31.z, r2.z
1685[66b30016_0016605d] dp2acc.mixed.low r5.z, r23.y, r25.z, r5.z
1686[66b30018_00186061] dp2acc.mixed.low r6.x, r24.y, r25.z, r6.x
1687[63be800e_000e000f] mad.f32 r3.z, r3.w, r31.y, r3.z
1688[c006007c_04c400ed] ldg.a.u32 r31.x, g[r4.x+(r29.z<<2)], 4
1689[200cc00f_00000078] mov.u32u32 r3.w, r30.x
1690[66b30016_4016605d] dp2acc.mixed.high r5.z, r23.y, r25.z, r5.z
1691[66b30018_40186061] dp2acc.mixed.high r6.x, r24.y, r25.z, r6.x
1692[66970024_00246015] dp2acc.mixed.low r9.x, r5.y, r11.z, r9.x
1693[200cc015_00000052] mov.u32u32 r5.y, r20.z
1694[66950016_0016600f] dp2acc.mixed.low r5.z, r3.w, r10.z, r5.z
1695[200cc00f_00000078] mov.u32u32 r3.w, r30.x
1696[66a0004a_004a604b] dp2acc.mixed.low r18.z, r18.w, r16.x, r18.z
1697[66970052_40246015] dp2acc.mixed.high r20.z, r5.y, r11.z, r9.x
1698[66a0004e_004e604f] dp2acc.mixed.low r19.z, r19.w, r16.x, r19.z
1699[66950016_4016600f] dp2acc.mixed.high r5.z, r3.w, r10.z, r5.z
1700[66a0004b_404a604b] dp2acc.mixed.high r18.w, r18.w, r16.x, r18.z
1701[66a00052_00526053] dp2acc.mixed.low r20.z, r20.w, r16.x, r20.z
1702[66a0004f_404e604f] dp2acc.mixed.high r19.w, r19.w, r16.x, r19.z
1703[66a30016_00166079] dp2acc.mixed.low r5.z, r30.y, r17.z, r5.z
1704[66a0804b_004b604c] dp2acc.mixed.low r18.w, r19.x, r16.y, r18.w
1705[66a00053_40526053] dp2acc.mixed.high r20.w, r20.w, r16.x, r20.z
1706[66a0804f_004f6050] dp2acc.mixed.low r19.w, r20.x, r16.y, r19.w
1707[66a30016_40166079] dp2acc.mixed.high r5.z, r30.y, r17.z, r5.z
1708[66a0804c_404b604c] dp2acc.mixed.high r19.x, r19.x, r16.y, r18.w
1709[66a08053_00536054] dp2acc.mixed.low r20.w, r21.x, r16.y, r20.w
1710[66a08050_404f6050] dp2acc.mixed.high r20.x, r20.x, r16.y, r19.w
1711[66a38016_0016607a] dp2acc.mixed.low r5.z, r30.z, r17.w, r5.z
1712[66b4804c_004c604d] dp2acc.mixed.low r19.x, r19.y, r26.y, r19.x
1713[66a08054_40536054] dp2acc.mixed.high r21.x, r21.x, r16.y, r20.w
1714[66b48050_00506051] dp2acc.mixed.low r20.x, r20.y, r26.y, r20.x
1715[66a38016_4016607a] dp2acc.mixed.high r5.z, r30.z, r17.w, r5.z
1716[66b4804d_404c604d] dp2acc.mixed.high r19.y, r19.y, r26.y, r19.x
1717[66b48054_00546055] dp2acc.mixed.low r21.x, r21.y, r26.y, r21.x
1718[66b48051_40506051] dp2acc.mixed.high r20.y, r20.y, r26.y, r20.x
1719[66b38016_0016607b] dp2acc.mixed.low r5.z, r30.w, r25.w, r5.z
1720[66948065_0065606c] dp2acc.mixed.low r25.y, r27.x, r10.y, r25.y
1721[66b48055_40546055] dp2acc.mixed.high r21.y, r21.y, r26.y, r21.x
1722[6697804d_004d605a] dp2acc.mixed.low r19.y, r22.z, r11.w, r19.y
1723[66b38016_4016607b] dp2acc.mixed.high r5.z, r30.w, r25.w, r5.z
1724[66978051_0051605e] dp2acc.mixed.low r20.y, r23.z, r11.w, r20.y
1725[66978055_0055606c] dp2acc.mixed.low r21.y, r27.x, r11.w, r21.y
1726[66948029_4065606c] dp2acc.mixed.high r10.y, r27.x, r10.y, r25.y
1727[42500016_00ce0016] sub.u r5.z, r5.z, r51.z
1728[6697805a_404d605a] dp2acc.mixed.high r22.z, r22.z, r11.w, r19.y
1729[6697805e_4051605e] dp2acc.mixed.high r23.z, r23.z, r11.w, r20.y
1730[6697806c_4055606c] dp2acc.mixed.high r27.x, r27.x, r11.w, r21.y
1731[20144016_00000016] cov.s32f32 r5.z, r5.z
1732[66a10029_0029606d] dp2acc.mixed.low r10.y, r27.y, r16.z, r10.y
1733[66a2005a_005a605b] dp2acc.mixed.low r22.z, r22.w, r17.x, r22.z
1734[66a2005e_005e605f] dp2acc.mixed.low r23.z, r23.w, r17.x, r23.z
1735[6380800d_000d0016] mad.f32 r3.y, r5.z, r0.y, r3.y
1736[66a2006c_006c606d] dp2acc.mixed.low r27.x, r27.y, r17.x, r27.x
1737[66a10042_4029606d] dp2acc.mixed.high r16.z, r27.y, r16.z, r10.y
1738[66a2005b_405a605b] dp2acc.mixed.high r22.w, r22.w, r17.x, r22.z
1739[66a2005f_405e605f] dp2acc.mixed.high r23.w, r23.w, r17.x, r23.z
1740[66a2006d_406c606d] dp2acc.mixed.high r27.y, r27.y, r17.x, r27.x
1741[66a18042_0042606e] dp2acc.mixed.low r16.z, r27.z, r16.w, r16.z
1742[66a2805b_005b605c] dp2acc.mixed.low r22.w, r23.x, r17.y, r22.w
1743[66a2805f_005f6060] dp2acc.mixed.low r23.w, r24.x, r17.y, r23.w
1744[66a2806d_006d606e] dp2acc.mixed.low r27.y, r27.z, r17.y, r27.y
1745[66a18043_4042606e] dp2acc.mixed.high r16.w, r27.z, r16.w, r16.z
1746[66a2805c_405b605c] dp2acc.mixed.high r23.x, r23.x, r17.y, r22.w
1747[66a28060_405f6060] dp2acc.mixed.high r24.x, r24.x, r17.y, r23.w
1748[66a2806e_406d606e] dp2acc.mixed.high r27.z, r27.z, r17.y, r27.y
1749[66b30043_0043606f] dp2acc.mixed.low r16.w, r27.w, r25.z, r16.w
1750[66b5005c_005c605d] dp2acc.mixed.low r23.x, r23.y, r26.z, r23.x
1751[66b50060_00606061] dp2acc.mixed.low r24.x, r24.y, r26.z, r24.x
1752[66b5006e_006e606f] dp2acc.mixed.low r27.z, r27.w, r26.z, r27.z
1753[66b30066_4043606f] dp2acc.mixed.high r25.z, r27.w, r25.z, r16.w
1754[66b5005d_405c605d] dp2acc.mixed.high r23.y, r23.y, r26.z, r23.x
1755[66b50061_40606061] dp2acc.mixed.high r24.y, r24.y, r26.z, r24.x
1756[66b5086f_406e606f] (nop1) dp2acc.mixed.high r27.w, r27.w, r26.z, r27.z
1757[6698085d_005de078] (nop3) dp2acc.mixed.low r23.y, r30.x, r12.x, r23.y
1758[66980878_405de078] (nop3) dp2acc.mixed.high r30.x, r30.x, r12.x, r23.y
1759[66a40878_0078e079] (nop3) dp2acc.mixed.low r30.x, r30.y, r18.x, r30.x
1760[66a40879_4078e079] (nop3) dp2acc.mixed.high r30.y, r30.y, r18.x, r30.x
1761[66a48879_0079e07a] (nop3) dp2acc.mixed.low r30.y, r30.z, r18.y, r30.y
1762[66a4887a_4079e07a] (nop3) dp2acc.mixed.high r30.z, r30.z, r18.y, r30.y
1763[66b5887a_007ae07b] (nop3) dp2acc.mixed.low r30.z, r30.w, r26.w, r30.z
1764[66b5887b_407ae07b] (nop3) dp2acc.mixed.high r30.w, r30.w, r26.w, r30.z
1765[4258087b_00ce007b] (nop3) sub.u r30.w, r30.w, r51.z
1766[2014407b_0000007b] cov.s32f32 r30.w, r30.w
1767[00000200_00000000] (rpt2)nop
1768[63810009_0009007b] mad.f32 r2.y, r30.w, r0.z, r2.y
1769[300cc001_0000007c] (sy)mov.u32u32 r0.y, r31.x
1770[66980061_0061e07c] (nop2) dp2acc.mixed.low r24.y, r31.x, r12.x, r24.y
1771[66950018_00186001] dp2acc.mixed.low r6.x, r0.y, r10.z, r6.x
1772[200cc001_0000007c] mov.u32u32 r0.y, r31.x
1773[6698007c_4061e07c] (nop2) dp2acc.mixed.high r31.x, r31.x, r12.x, r24.y
1774[66950018_40186001] dp2acc.mixed.high r6.x, r0.y, r10.z, r6.x
1775[66a4007c_007ce07d] (nop2) dp2acc.mixed.low r31.x, r31.y, r18.x, r31.x
1776[66a30818_0018e07d] (nop3) dp2acc.mixed.low r6.x, r31.y, r17.z, r6.x
1777[66a30018_4018607d] dp2acc.mixed.high r6.x, r31.y, r17.z, r6.x
1778[66a4007d_407ce07d] (nop2) dp2acc.mixed.high r31.y, r31.y, r18.x, r31.x
1779[66a38018_0018607e] dp2acc.mixed.low r6.x, r31.z, r17.w, r6.x
1780[66a4807d_007de07e] (nop2) dp2acc.mixed.low r31.y, r31.z, r18.y, r31.y
1781[66a38018_4018607e] dp2acc.mixed.high r6.x, r31.z, r17.w, r6.x
1782[66a4807e_407de07e] (nop2) dp2acc.mixed.high r31.z, r31.z, r18.y, r31.y
1783[66b38018_0018607f] dp2acc.mixed.low r6.x, r31.w, r25.w, r6.x
1784[66b5807e_007ee07f] (nop2) dp2acc.mixed.low r31.z, r31.w, r26.w, r31.z
1785[66b38018_4018607f] dp2acc.mixed.high r6.x, r31.w, r25.w, r6.x
1786[66b5807f_407ee07f] (nop2) dp2acc.mixed.high r31.w, r31.w, r26.w, r31.z
1787[42500018_00d20018] sub.u r6.x, r6.x, r52.z
1788[4258007f_00d2007f] (nop2) sub.u r31.w, r31.w, r52.z
1789[20144018_00000018] cov.s32f32 r6.x, r6.x
1790[2014407f_0000007f] cov.s32f32 r31.w, r31.w
1791[00000100_00000000] (rpt1)nop
1792[6389000c_000c0018] mad.f32 r3.x, r6.x, r4.z, r3.x
1793[c006000f_04c400ef] ldg.a.u32 r3.w, g[r4.x+(r29.w<<2)], 4
1794[63898008_0008007f] mad.f32 r2.x, r31.w, r4.w, r2.x
1795[76950066_0066600f] (sy)dp2acc.mixed.low r25.z, r3.w, r10.z, r25.z
1796[6698006f_006f600f] dp2acc.mixed.low r27.w, r3.w, r12.x, r27.w
1797[200cc001_00000010] mov.u32u32 r0.y, r4.x
1798[00000000_00000000] nop
1799[6695002a_4066600f] dp2acc.mixed.high r10.z, r3.w, r10.z, r25.z
1800[6698000f_406fe00f] (nop2) dp2acc.mixed.high r3.w, r3.w, r12.x, r27.w
1801[66a3002a_002a6001] dp2acc.mixed.low r10.z, r0.y, r17.z, r10.z
1802[66a4000f_000f6010] dp2acc.mixed.low r3.w, r4.x, r18.x, r3.w
1803[200cc001_00000010] mov.u32u32 r0.y, r4.x
1804[00000100_00000000] (rpt1)nop
1805[66a40010_400f6010] dp2acc.mixed.high r4.x, r4.x, r18.x, r3.w
1806[66a30046_402ae001] (nop2) dp2acc.mixed.high r17.z, r0.y, r17.z, r10.z
1807[66a48010_00106011] dp2acc.mixed.low r4.x, r4.y, r18.y, r4.x
1808[66a38846_0046e011] (nop3) dp2acc.mixed.low r17.z, r4.y, r17.w, r17.z
1809[66a38047_40466011] dp2acc.mixed.high r17.w, r4.y, r17.w, r17.z
1810[66a48011_4010e011] (nop2) dp2acc.mixed.high r4.y, r4.y, r18.y, r4.x
1811[66b38047_00476012] dp2acc.mixed.low r17.w, r4.z, r25.w, r17.w
1812[66b58011_0011e012] (nop2) dp2acc.mixed.low r4.y, r4.z, r26.w, r4.y
1813[66b38067_40476012] dp2acc.mixed.high r25.w, r4.z, r25.w, r17.w
1814[66b58012_4011e012] (nop2) dp2acc.mixed.high r4.z, r4.z, r26.w, r4.y
1815[42500067_00d70067] sub.u r25.w, r25.w, r53.w
1816[42580012_00d70012] (nop2) sub.u r4.z, r4.z, r53.w
1817[20144067_00000067] cov.s32f32 r25.w, r25.w
1818[20144012_00000012] cov.s32f32 r4.z, r4.z
1819[00000100_00000000] (rpt1)nop
1820[639c800b_000b0067] mad.f32 r2.w, r25.w, r14.y, r2.w
1821[63930007_00070012] mad.f32 r1.w, r4.z, r9.z, r1.w
1822[01000000_fffff904] jump #l34
1823[429000f8_100a0006] l1823:
1823[429000f8_100a0006] cmps.u.lt p0.x, r1.z, c2.z
1824[42984826_100a0006] (nop3) cmps.u.lt hr9.z, r1.z, c2.z
1825[00000100_00000000] (rpt1)nop
1826[06820000_00000000] predt
1827[200cc0dd_00000005] mov.u32u32 r55.y, r1.y
1828[46f000dc_2010100c] shr.b r55.x, c3.x, 16
1829[46d00014_20010000] shl.b r5.x, r0.x, 1
1830[202cc015_00000006] mov.u32u32 r5.y, c1.z
1831[202cc016_00000007] mov.u32u32 r5.z, c1.w
1832[465010de_100c00dd] (ss)mull.u r55.z, r55.y, c3.x
1833[46f000df_201000dd] shr.b r55.w, r55.y, 16
1834[465000dc_00dc00dd] mull.u r55.x, r55.y, r55.x
1835[465000df_00df100c] mull.u r55.w, c3.x, r55.w
1836[46d000dc_201000dc] shl.b r55.x, r55.x, 16
1837[46d000df_201000df] shl.b r55.w, r55.w, 16
1838[421000dc_00de00dc] add.u r55.x, r55.x, r55.z
1839[421008df_00dc00df] (nop1) add.u r55.w, r55.w, r55.x
1840[42181814_001400df] (ss)(nop3) add.u r5.x, r55.w, r5.x
1841[00000200_00000000] (rpt2)nop
1842[c0d62b14_0180001c] stg.a.u32 g[r5.y+(r5.x<<2)], r3.z, 1
1843[07820000_00000000] prede
1844[00000600_00000000] (rpt6)nop
1845[42180806_20010006] (nop3) add.u r1.z, r1.z, 1
1846[429000f8_100a0006] cmps.u.lt p0.x, r1.z, c2.z
1847[4298480c_100a0006] (nop3) cmps.u.lt hr3.x, r1.z, c2.z
1848[00000100_00000000] (rpt1)nop
1849[06820000_00000000] predt
1850[200cc0c1_00000005] mov.u32u32 r48.y, r1.y
1851[46f000c0_2010100c] shr.b r48.x, c3.x, 16
1852[46d00017_20010000] shl.b r5.w, r0.x, 1
1853[202cc018_00000006] mov.u32u32 r6.x, c1.z
1854[202cc019_00000007] mov.u32u32 r6.y, c1.w
1855[465010c2_100c00c1] (ss)mull.u r48.z, r48.y, c3.x
1856[465000c0_00c000c1] mull.u r48.x, r48.y, r48.x
1857[46d000c0_201000c0] shl.b r48.x, r48.x, 16
1858[46f000c1_201000c1] shr.b r48.y, r48.y, 16
1859[421000c0_00c200c0] add.u r48.x, r48.x, r48.z
1860[465000c1_00c1100c] mull.u r48.y, c3.x, r48.y
1861[46d000c1_201000c1] shl.b r48.y, r48.y, 16
1862[421000c1_00c000c1] add.u r48.y, r48.y, r48.x
1863[421008c1_200100c1] (nop1) add.u r48.y, r48.y, 1
1864[42181817_001700c1] (ss)(nop3) add.u r5.w, r48.y, r5.w
1865[00000200_00000000] (rpt2)nop
1866[c0d63117_01800014] stg.a.u32 g[r6.x+(r5.w<<2)], r2.z, 1
1867[07820000_00000000] prede
1868[00000600_00000000] (rpt6)nop
1869[42904ac6_100b00c6] (rpt2)cmps.u.lt hr49.z, (r)r49.z, c2.w
1870[438818f8_002600c6] (ss)(nop3) and.b p0.x, hr49.z, hr9.z
1871[00000200_00000000] (rpt2)nop
1872[06820000_00000000] predt
1873[46f000c5_2010100c] shr.b r49.y, c3.x, 16
1874[465000c9_100c00c6] mull.u r50.y, r49.z, c3.x
1875[46f000ca_201000c6] shr.b r50.z, r49.z, 16
1876[465000c5_00c500c6] mull.u r49.y, r49.z, r49.y
1877[465000ca_00ca100c] mull.u r50.z, c3.x, r50.z
1878[46d000c5_201000c5] shl.b r49.y, r49.y, 16
1879[46d000ca_201000ca] shl.b r50.z, r50.z, 16
1880[421000c5_00c900c5] add.u r49.y, r49.y, r50.y
1881[421000ca_00c500ca] add.u r50.z, r50.z, r49.y
1882[46d0001a_20010000] shl.b r6.z, r0.x, 1
1883[202cc01b_00000006] mov.u32u32 r6.w, c1.z
1884[202cc01c_00000007] mov.u32u32 r7.x, c1.w
1885[00000000_00000000] nop
1886[4218181a_001a00ca] (ss)(nop3) add.u r6.z, r50.z, r6.z
1887[00000200_00000000] (rpt2)nop
1888[c0d6371a_0180001a] stg.a.u32 g[r6.w+(r6.z<<2)], r3.y, 1
1889[07820000_00000000] prede
1890[00000600_00000000] (rpt6)nop
1891[438808f8_000c00c6] (nop3) and.b p0.x, hr49.z, hr3.x
1892[00000200_00000000] (rpt2)nop
1893[06820000_00000000] predt
1894[46f000cb_2010100c] shr.b r50.w, c3.x, 16
1895[465000cc_100c00c6] mull.u r51.x, r49.z, c3.x
1896[465000cb_00cb00c6] mull.u r50.w, r49.z, r50.w
1897[46d000cb_201000cb] shl.b r50.w, r50.w, 16
1898[46f000c6_201000c6] shr.b r49.z, r49.z, 16
1899[421000cb_00cc00cb] add.u r50.w, r50.w, r51.x
1900[465000c6_00c6100c] mull.u r49.z, c3.x, r49.z
1901[46d000c6_201000c6] shl.b r49.z, r49.z, 16
1902[421000c6_00cb00c6] add.u r49.z, r49.z, r50.w
1903[421000c6_200100c6] add.u r49.z, r49.z, 1
1904[46d0001d_20010000] shl.b r7.y, r0.x, 1
1905[202cc01e_00000006] mov.u32u32 r7.z, c1.z
1906[202cc01f_00000007] mov.u32u32 r7.w, c1.w
1907[00000000_00000000] nop
1908[4218181d_001d00c6] (ss)(nop3) add.u r7.y, r49.z, r7.y
1909[00000200_00000000] (rpt2)nop
1910[c0d63d1d_01800012] stg.a.u32 g[r7.z+(r7.y<<2)], r2.y, 1
1911[07820000_00000000] prede
1912[00000600_00000000] (rpt6)nop
1913[438808f8_002600c7] (nop3) and.b p0.x, hr49.w, hr9.z
1914[00000200_00000000] (rpt2)nop
1915[06820000_00000000] predt
1916[46f000cd_2010100c] shr.b r51.y, c3.x, 16
1917[465000ce_100c00c7] mull.u r51.z, r49.w, c3.x
1918[46f000cf_201000c7] shr.b r51.w, r49.w, 16
1919[465000cd_00cd00c7] mull.u r51.y, r49.w, r51.y
1920[465000cf_00cf100c] mull.u r51.w, c3.x, r51.w
1921[46d000cd_201000cd] shl.b r51.y, r51.y, 16
1922[46d000cf_201000cf] shl.b r51.w, r51.w, 16
1923[421000cd_00ce00cd] add.u r51.y, r51.y, r51.z
1924[421000cf_00cd00cf] add.u r51.w, r51.w, r51.y
1925[46d00020_20010000] shl.b r8.x, r0.x, 1
1926[202cc021_00000006] mov.u32u32 r8.y, c1.z
1927[202cc022_00000007] mov.u32u32 r8.z, c1.w
1928[00000000_00000000] nop
1929[42181820_002000cf] (ss)(nop3) add.u r8.x, r51.w, r8.x
1930[00000200_00000000] (rpt2)nop
1931[c0d64320_01800018] stg.a.u32 g[r8.y+(r8.x<<2)], r3.x, 1
1932[07820000_00000000] prede
1933[00000600_00000000] (rpt6)nop
1934[438808f8_000c00c7] (nop3) and.b p0.x, hr49.w, hr3.x
1935[00000200_00000000] (rpt2)nop
1936[06820000_00000000] predt
1937[46f000d0_2010100c] shr.b r52.x, c3.x, 16
1938[465000d1_100c00c7] mull.u r52.y, r49.w, c3.x
1939[465000d0_00d000c7] mull.u r52.x, r49.w, r52.x
1940[46d000d0_201000d0] shl.b r52.x, r52.x, 16
1941[46f000c7_201000c7] shr.b r49.w, r49.w, 16
1942[421000d0_00d100d0] add.u r52.x, r52.x, r52.y
1943[465000c7_00c7100c] mull.u r49.w, c3.x, r49.w
1944[46d000c7_201000c7] shl.b r49.w, r49.w, 16
1945[421000c7_00d000c7] add.u r49.w, r49.w, r52.x
1946[421000c7_200100c7] add.u r49.w, r49.w, 1
1947[46d00023_20010000] shl.b r8.w, r0.x, 1
1948[202cc024_00000006] mov.u32u32 r9.x, c1.z
1949[202cc025_00000007] mov.u32u32 r9.y, c1.w
1950[00000000_00000000] nop
1951[42181823_002300c7] (ss)(nop3) add.u r8.w, r49.w, r8.w
1952[00000200_00000000] (rpt2)nop
1953[c0d64923_01800010] stg.a.u32 g[r9.x+(r8.w<<2)], r2.x, 1
1954[07820000_00000000] prede
1955[00000600_00000000] (rpt6)nop
1956[438808f8_002600c8] (nop3) and.b p0.x, hr50.x, hr9.z
1957[00000200_00000000] (rpt2)nop
1958[06820000_00000000] predt
1959[46f000d2_2010100c] shr.b r52.z, c3.x, 16
1960[465000d3_100c00c8] mull.u r52.w, r50.x, c3.x
1961[46f000d4_201000c8] shr.b r53.x, r50.x, 16
1962[465000d2_00d200c8] mull.u r52.z, r50.x, r52.z
1963[465000d4_00d4100c] mull.u r53.x, c3.x, r53.x
1964[46d000d2_201000d2] shl.b r52.z, r52.z, 16
1965[46d000d4_201000d4] shl.b r53.x, r53.x, 16
1966[421000d2_00d300d2] add.u r52.z, r52.z, r52.w
1967[421000d4_00d200d4] add.u r53.x, r53.x, r52.z
1968[46d00026_20010000] shl.b r9.z, r0.x, 1
1969[202cc027_00000006] mov.u32u32 r9.w, c1.z
1970[202cc028_00000007] mov.u32u32 r10.x, c1.w
1971[00000000_00000000] nop
1972[42181826_002600d4] (ss)(nop3) add.u r9.z, r53.x, r9.z
1973[00000200_00000000] (rpt2)nop
1974[c0d64f26_01800016] stg.a.u32 g[r9.w+(r9.z<<2)], r2.w, 1
1975[07820000_00000000] prede
1976[00000600_00000000] (rpt6)nop
1977[438808f8_000c00c8] (nop3) and.b p0.x, hr50.x, hr3.x
1978[00000200_00000000] (rpt2)nop
1979[06820000_00000000] predt
1980[46f000d5_2010100c] shr.b r53.y, c3.x, 16
1981[465000d6_100c00c8] mull.u r53.z, r50.x, c3.x
1982[465000d5_00d500c8] mull.u r53.y, r50.x, r53.y
1983[46d000d5_201000d5] shl.b r53.y, r53.y, 16
1984[46f000c8_201000c8] shr.b r50.x, r50.x, 16
1985[421000d5_00d600d5] add.u r53.y, r53.y, r53.z
1986[465000c8_00c8100c] mull.u r50.x, c3.x, r50.x
1987[46d000c8_201000c8] shl.b r50.x, r50.x, 16
1988[421000c8_00d500c8] add.u r50.x, r50.x, r53.y
1989[421000c8_200100c8] add.u r50.x, r50.x, 1
1990[46d00000_20010000] shl.b r0.x, r0.x, 1
1991[202cc029_00000006] mov.u32u32 r10.y, c1.z
1992[202cc02a_00000007] mov.u32u32 r10.z, c1.w
1993[00000000_00000000] nop
1994[42181800_000000c8] (ss)(nop3) add.u r0.x, r50.x, r0.x
1995[00000200_00000000] (rpt2)nop
1996[c0d65300_0180000e] stg.a.u32 g[r10.y+(r0.x<<2)], r1.w, 1
1997[07820000_00000000] prede
1998[08000600_00000000] l1998:
1998[08000600_00000000] (jp)(rpt6)nop
1999[03000000_00000000] end
2000[00000000_00000000] nop
2001[00000000_00000000] nop
2002[00000000_00000000] nop
2003[00000000_00000000] nop
2004[00000000_00000000] nop
2005[00000000_00000000] nop
2006[00000000_00000000] nop
2007[00000000_00000000] nop
2008[00000000_00000000] nop
2009[00000000_00000000] nop
2010[00000000_00000000] nop
2011[00000000_00000000] nop
2012[00000000_00000000] nop
2013[00000000_00000000] nop
2014[00000000_00000000] nop
2015[00000000_00000000] nop
