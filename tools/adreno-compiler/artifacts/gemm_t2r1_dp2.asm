  0[03820000_00000006] shps #l6
  1[02820000_00000005] getone #l6
  2[421000c3_27ff100b] add.u r48.w, c2.w, -1
  3[00001000_00000000] (ss)nop
  4[c7060010_01800186] stc.u32 c[16], r48.w, 1
  5[14021000_00000000] (sy)(ss)shpe
  6[4ed000c0_200600c0] l6:
  6[4ed000c0_200600c0] (jp)shl.b r48.x, r48.x, 6
  7[46d000c1_200200c1] shl.b r48.y, r48.y, 2
  8[429340c8_100b00c1] cmps.u.ge hr50.x, r48.y, c2.w
  9[20244003_00000008] mov.f32f32 r0.w, c2.x
 10[204cc004_00000000] mov.u32u32 r1.x, 0
 11[42101000_000000c0] (ss)add.u r0.x, r48.x, r0.x
 12[42ad00fa_200000c8] (nop2) cmps.s.ne p0.z, hr50.x, h(0)
 13[429b08f9_100a0000] (nop3) cmps.u.ge p0.y, r0.x, c2.z
 14[00000200_00000000] (rpt2)nop
 15[00c04020_00000478] brao p0.z, p0.y, #l1159
 16[421000c5_200100c1] add.u r49.y, r48.y, 1
 17[421000c6_200200c1] add.u r49.z, r48.y, 2
 18[421000c7_200300c1] add.u r49.w, r48.y, 3
 19[204cc0cb_00000000] mov.u32u32 r50.w, 0
 20[42d00ac8_101000c5] (rpt2)min.u r50.x, (r)r49.y, c4.x
 21[42100005_00001009] add.u r1.y, c2.y, r0.x
 22[204cc006_00000000] mov.u32u32 r1.z, 0
 23[204cc009_00000000] mov.u32u32 r2.y, 0
 24[204cc008_00000000] mov.u32u32 r2.x, 0
 25[204cc007_00000000] mov.u32u32 r1.w, 0
 26[429340d8_100800cb] l26:
 26[429340d8_100800cb] cmps.u.ge hr54.x, r50.w, c2.x
 27[42ad18f9_200000d8] (ss)(nop3) cmps.s.ne p0.y, hr54.x, h(0)
 28[00000200_00000000] (rpt2)nop
 29[00a00000_0000041d] br p0.y, #l1082
 30[46f000cd_20101008] shr.b r51.y, c2.x, 16
 31[465000ce_100800c1] mull.u r51.z, r48.y, c2.x
 32[46f000cf_201000c1] shr.b r51.w, r48.y, 16
 33[465000cd_00cd00c1] mull.u r51.y, r48.y, r51.y
 34[465000cf_00cf1008] mull.u r51.w, c2.x, r51.w
 35[46d000cd_201000cd] shl.b r51.y, r51.y, 16
 36[46d000cf_201000cf] shl.b r51.w, r51.w, 16
 37[421000cd_00ce00cd] add.u r51.y, r51.y, r51.z
 38[421000cf_00cd00cf] add.u r51.w, r51.w, r51.y
 39[421000cf_00cb00cf] add.u r51.w, r51.w, r50.w
 40[46f000d0_201000cf] shr.b r52.x, r51.w, 16
 41[465000d0_00d02049] mull.u r52.x, 73, r52.x
 42[465000cf_204900cf] mull.u r51.w, r51.w, 73
 43[46d000d0_201000d0] shl.b r52.x, r52.x, 16
 44[421000d0_00cf00d0] add.u r52.x, r52.x, r51.w
 45[46f002d1_20101008] (rpt2)shr.b r52.y, c2.x, 16
 46[46500ac2_100800c8] (rpt2)mull.u r48.z, (r)r50.x, c2.x
 47[46580ad4_00d100c8] (rpt2)mull.u r53.x, (r)r50.x, (r)r52.y
 48[46d00ad7_201000d4] (rpt2)shl.b r53.w, (r)r53.x, 16
 49[202cc00b_00000004] mov.u32u32 r2.w, c1.x
 50[202cc00c_00000005] mov.u32u32 r3.x, c1.y
 51[4650000a_10080005] mull.u r2.z, r1.y, c2.x
 52[202cc00d_00000000] mov.u32u32 r3.y, c0.x
 53[6181800a_000a0005] madsh.m16 r2.z, r1.y, r0.w, r2.z
 54[202cc00e_00000001] mov.u32u32 r3.z, c0.y
 55[42101016_204100d0] (ss)add.u r5.z, r52.x, 65
 56[42100017_204500d0] add.u r5.w, r52.x, 69
 57[200cc018_000000d0] mov.u32u32 r6.x, r52.x
 58[4210001d_200100d0] add.u r7.y, r52.x, 1
 59[4210001e_200500d0] add.u r7.z, r52.x, 5
 60[4210001f_00d02009] add.u r7.w, 9, r52.x
 61[42100020_00d0200d] add.u r8.x, 13, r52.x
 62[c0060019_04c2c02d] ldg.a.u32 r6.y, g[r2.w+(r5.z<<2)], 4
 63[42100021_00d02011] add.u r8.y, 17, r52.x
 64[c006002d_04c2c02f] ldg.a.u32 r11.y, g[r2.w+(r5.w<<2)], 4
 65[42100022_00d02015] add.u r8.z, 21, r52.x
 66[c0060031_01c2c031] ldg.a.u32 r12.y, g[r2.w+(r6.x<<2)], 1
 67[42100023_00d02019] add.u r8.w, 25, r52.x
 68[42100024_00d0201d] add.u r9.x, 29, r52.x
 69[42100025_00d02021] add.u r9.y, 33, r52.x
 70[42100026_00d02025] add.u r9.z, 37, r52.x
 71[42100027_00d02029] add.u r9.w, 41, r52.x
 72[42100028_00d0202d] add.u r10.x, 45, r52.x
 73[42100029_00d02031] add.u r10.y, 49, r52.x
 74[4210002a_00d02035] add.u r10.z, 53, r52.x
 75[4210002b_00d02039] add.u r10.w, 57, r52.x
 76[4210002c_00d0203d] add.u r11.x, 61, r52.x
 77[6182800a_000a1008] madsh.m16 r2.z, c2.x, r1.y, r2.z
 78[202cc00f_00000002] mov.u32u32 r3.w, c0.z
 79[202cc010_00000003] mov.u32u32 r4.x, c0.w
 80[204cc012_03030303] mov.u32u32 r4.z, 0x3030303
 81[4218080a_00cb000a] (nop3) add.u r2.z, r2.z, r50.w
 82[46d80811_2004000a] (nop3) shl.b r4.y, r2.z, 4
 83[42100013_20040011] add.u r4.w, r4.y, 4
 84[42100014_20080011] add.u r5.x, r4.y, 8
 85[42100015_200c0011] add.u r5.y, r4.y, 12
 86[300cc0da_00000019] (sy)mov.u32u32 r54.z, r6.y
 87[200cc0db_0000001a] mov.u32u32 r54.w, r6.z
 88[200cc0dc_0000001b] mov.u32u32 r55.x, r6.w
 89[200cc0dd_0000001c] mov.u32u32 r55.y, r7.x
 90[200cc0cc_0000002d] mov.u32u32 r51.x, r11.y
 91[200cc0cd_0000002e] mov.u32u32 r51.y, r11.z
 92[200cc0ce_0000002f] mov.u32u32 r51.z, r11.w
 93[200cc0cf_00000030] mov.u32u32 r51.w, r12.x
 94[46d010d0_201000da] (ss)shl.b r52.x, r54.z, 16
 95[471000d1_201000da] ashr.b r52.y, r54.z, 16
 96[471000d4_201000db] ashr.b r53.x, r54.w, 16
 97[46d009d5_201000dc] (rpt1)shl.b r53.y, (r)r55.x, 16
 98[471000d2_201000d0] ashr.b r52.z, r52.x, 16
 99[46d000da_201000cc] shl.b r54.z, r51.x, 16
100[471009dc_201000dc] (rpt1)ashr.b r55.x, (r)r55.x, 16
101[421000d2_00d100d2] add.u r52.z, r52.z, r52.y
102[46f000d0_201000c9] shr.b r52.x, r50.y, 16
103[471000da_201000da] ashr.b r54.z, r54.z, 16
104[46d000d1_201000db] shl.b r52.y, r54.w, 16
105[471000d3_201000d1] ashr.b r52.w, r52.y, 16
106[46d000db_201000cd] shl.b r54.w, r51.y, 16
107[421000d2_00d300d2] add.u r52.z, r52.z, r52.w
108[471000db_201000db] ashr.b r54.w, r54.w, 16
109[421000d2_00d400d2] add.u r52.z, r52.z, r53.x
110[471000d3_201000cc] ashr.b r52.w, r51.x, 16
111[471000d4_201000d5] ashr.b r53.x, r53.y, 16
112[421000cc_00c200d7] add.u r51.x, r53.w, r48.z
113[421000d2_00d400d2] add.u r52.z, r52.z, r53.x
114[471000d5_201000d6] ashr.b r53.y, r53.z, 16
115[421000d2_00dc00d2] add.u r52.z, r52.z, r55.x
116[471000d4_201000cd] ashr.b r53.x, r51.y, 16
117[471000d6_201000cf] ashr.b r53.z, r51.w, 16
118[421000d2_00d500d2] add.u r52.z, r52.z, r53.y
119[46d000dc_201000ce] shl.b r55.x, r51.z, 16
120[421000cd_00c300d8] add.u r51.y, r54.x, r48.w
121[421000d2_00dd00d2] add.u r52.z, r52.z, r55.y
122[471000d5_201000ce] ashr.b r53.y, r51.z, 16
123[471000dc_201000dc] ashr.b r55.x, r55.x, 16
124[421000d2_00da00d2] add.u r52.z, r52.z, r54.z
125[46d000dd_201000cf] shl.b r55.y, r51.w, 16
126[421000ce_00c400d9] add.u r51.z, r54.y, r49.x
127[421000d2_00d300d2] add.u r52.z, r52.z, r52.w
128[471000dd_201000dd] ashr.b r55.y, r55.y, 16
129[46f000cf_201000c8] shr.b r51.w, r50.x, 16
130[421000d2_00db00d2] add.u r52.z, r52.z, r54.w
131[465000d3_00cf1008] mull.u r52.w, c2.x, r51.w
132[421000d2_00d400d2] add.u r52.z, r52.z, r53.x
133[421000d2_00dc00d2] add.u r52.z, r52.z, r55.x
134[465000d4_00d01008] mull.u r53.x, c2.x, r52.x
135[421000d2_00d500d2] add.u r52.z, r52.z, r53.y
136[46d000d7_201000d4] shl.b r53.w, r53.x, 16
137[421000d2_00dd00d2] add.u r52.z, r52.z, r55.y
138[421000da_00cd00d7] add.u r54.z, r53.w, r51.y
139[421000d2_00d600d2] add.u r52.z, r52.z, r53.z
140[421000dd_00cb00da] add.u r55.y, r54.z, r50.w
141[46d000d6_201000d3] shl.b r53.z, r52.w, 16
142[46f000c3_201000dd] shr.b r48.w, r55.y, 16
143[465000cd_204900dd] mull.u r51.y, r55.y, 73
144[421000d9_00cc00d6] add.u r54.y, r53.z, r51.x
145[465000d0_00c32049] mull.u r52.x, 73, r48.w
146[421000dc_00cb00d9] add.u r55.x, r54.y, r50.w
147[46d000d4_201000d0] shl.b r53.x, r52.x, 16
148[46f000c2_201000dc] shr.b r48.z, r55.x, 16
149[465000cc_204900dc] mull.u r51.x, r55.x, 73
150[421000d7_00cd00d4] add.u r53.w, r53.x, r51.y
151[465000cf_00c22049] mull.u r51.w, 73, r48.z
152[46d000d3_201000cf] shl.b r52.w, r51.w, 16
153[421000d6_00cc00d3] add.u r53.z, r52.w, r51.x
154[46f000d1_201000ca] shr.b r52.y, r50.z, 16
155[465000d5_00d11008] mull.u r53.y, c2.x, r52.y
156[46d000d8_201000d5] shl.b r54.x, r53.y, 16
157[421000db_00ce00d8] add.u r54.w, r54.x, r51.z
158[421000de_00cb00db] add.u r55.z, r54.w, r50.w
159[46f000c4_201000de] shr.b r49.x, r55.z, 16
160[465000ce_204900de] mull.u r51.z, r55.z, 73
161[465000d1_00c42049] mull.u r52.y, 73, r49.x
162[46d000d5_201000d1] shl.b r53.y, r52.y, 16
163[421000d8_00ce00d5] add.u r54.x, r53.y, r51.z
164[421000cb_200100cb] add.u r50.w, r50.w, 1
165[42101035_204100d7] (ss)add.u r13.y, r53.w, 65
166[42100032_204100d6] add.u r12.z, r53.z, 65
167[42100033_204500d6] add.u r12.w, r53.z, 69
168[200cc034_000000d6] mov.u32u32 r13.x, r53.z
169[42100036_204500d7] add.u r13.z, r53.w, 69
170[200cc037_000000d7] mov.u32u32 r13.w, r53.w
171[42100038_204100d8] add.u r14.x, r54.x, 65
172[4210003d_204500d8] add.u r15.y, r54.x, 69
173[c0060039_04c2c065] ldg.a.u32 r14.y, g[r2.w+(r12.z<<2)], 4
174[200cc03e_000000d8] mov.u32u32 r15.z, r54.x
175[c006006f_04c2c067] ldg.a.u32 r27.w, g[r2.w+(r12.w<<2)], 4
176[42100040_200100d7] add.u r16.x, r53.w, 1
177[c0060073_01c2c069] ldg.a.u32 r28.w, g[r2.w+(r13.x<<2)], 1
178[c0060074_04c2c06b] ldg.a.u32 r29.x, g[r2.w+(r13.y<<2)], 4
179[4210003f_200100d6] add.u r15.w, r53.z, 1
180[c0060078_04c2c06d] ldg.a.u32 r30.x, g[r2.w+(r13.z<<2)], 4
181[42100042_200500d6] add.u r16.z, r53.z, 5
182[c006007c_01c2c06f] ldg.a.u32 r31.x, g[r2.w+(r13.w<<2)], 1
183[42100045_00d62009] add.u r17.y, 9, r53.z
184[c0060016_04c2c071] ldg.a.u32 r5.z, g[r2.w+(r14.x<<2)], 4
185[42100048_00d6200d] add.u r18.x, 13, r53.z
186[c006002d_04c2c07b] ldg.a.u32 r11.y, g[r2.w+(r15.y<<2)], 4
187[4210004b_00d62011] add.u r18.w, 17, r53.z
188[00001000_00000000] (ss)nop
189[c0060032_01c2c07d] ldg.a.u32 r12.z, g[r2.w+(r15.z<<2)], 1
190[c0060033_01c34015] ldg.a.u32 r12.w, g[r3.y+(r2.z<<2)], 1
191[c0060034_04c3c023] ldg.a.u32 r13.x, g[r3.w+(r4.y<<2)], 4
192[4210004e_00d62015] add.u r19.z, 21, r53.z
193[42100051_00d62019] add.u r20.y, 25, r53.z
194[42100054_00d6201d] add.u r21.x, 29, r53.z
195[42100057_00d62021] add.u r21.w, 33, r53.z
196[4210005a_00d62025] add.u r22.z, 37, r53.z
197[4210005d_00d62029] add.u r23.y, 41, r53.z
198[42100060_00d6202d] add.u r24.x, 45, r53.z
199[42100063_00d62031] add.u r24.w, 49, r53.z
200[42100066_00d62035] add.u r25.z, 53, r53.z
201[42100069_00d62039] add.u r26.y, 57, r53.z
202[4210006c_00d6203d] add.u r27.x, 61, r53.z
203[42100043_200500d7] add.u r16.w, r53.w, 5
204[42100046_00d72009] add.u r17.z, 9, r53.w
205[42100049_00d7200d] add.u r18.y, 13, r53.w
206[4210004c_00d72011] add.u r19.x, 17, r53.w
207[4210004f_00d72015] add.u r19.w, 21, r53.w
208[42100052_00d72019] add.u r20.z, 25, r53.w
209[42100055_00d7201d] add.u r21.y, 29, r53.w
210[42100058_00d72021] add.u r22.x, 33, r53.w
211[4210005b_00d72025] add.u r22.w, 37, r53.w
212[4210005e_00d72029] add.u r23.z, 41, r53.w
213[42100061_00d7202d] add.u r24.y, 45, r53.w
214[42100064_00d72031] add.u r25.x, 49, r53.w
215[42100067_00d72035] add.u r25.w, 53, r53.w
216[4210006a_00d72039] add.u r26.z, 57, r53.w
217[4210006d_00d7203d] add.u r27.y, 61, r53.w
218[42100041_200100d8] add.u r16.y, r54.x, 1
219[42100044_200500d8] add.u r17.x, r54.x, 5
220[42100047_00d82009] add.u r17.w, 9, r54.x
221[4210004a_00d8200d] add.u r18.z, 13, r54.x
222[4210004d_00d82011] add.u r19.y, 17, r54.x
223[42100050_00d82015] add.u r20.x, 21, r54.x
224[42100053_00d82019] add.u r20.w, 25, r54.x
225[42100056_00d8201d] add.u r21.z, 29, r54.x
226[42100059_00d82021] add.u r22.y, 33, r54.x
227[4210005c_00d82025] add.u r23.x, 37, r54.x
228[4210005f_00d82029] add.u r23.w, 41, r54.x
229[42100062_00d8202d] add.u r24.z, 45, r54.x
230[42100065_00d82031] add.u r25.y, 49, r54.x
231[42100068_00d82035] add.u r26.x, 53, r54.x
232[4210006b_00d82039] add.u r26.w, 57, r54.x
233[4210006e_00d8203d] add.u r27.z, 61, r54.x
234[300cc0d9_00000039] (sy)mov.u32u32 r54.y, r14.y
235[200cc0da_0000003a] mov.u32u32 r54.z, r14.z
236[200cc0db_0000003b] mov.u32u32 r54.w, r14.w
237[200cc0dc_0000003c] mov.u32u32 r55.x, r15.x
238[200cc0cc_0000006f] mov.u32u32 r51.x, r27.w
239[200cc0cd_00000070] mov.u32u32 r51.y, r28.x
240[200cc0ce_00000071] mov.u32u32 r51.z, r28.y
241[200cc0cf_00000072] mov.u32u32 r51.w, r28.z
242[200cc0d3_00000074] mov.u32u32 r52.w, r29.x
243[200cc0d4_00000075] mov.u32u32 r53.x, r29.y
244[200cc0d5_00000076] mov.u32u32 r53.y, r29.z
245[200cc0d6_00000077] mov.u32u32 r53.z, r29.w
246[200cc0dd_0000007a] mov.u32u32 r55.y, r30.z
247[200cc0de_0000007b] mov.u32u32 r55.z, r30.w
248[200cc0d7_00000078] mov.u32u32 r53.w, r30.x
249[200cc0d8_00000079] mov.u32u32 r54.x, r30.y
250[200cc0c2_00000018] mov.u32u32 r48.z, r6.x
251[200cc0df_00000016] mov.u32u32 r55.w, r5.z
252[200cc0c4_0000002d] mov.u32u32 r49.x, r11.y
253[200cc0d0_0000002e] mov.u32u32 r52.x, r11.z
254[200cc0d1_0000002f] mov.u32u32 r52.y, r11.w
255[200cc0c0_00000017] mov.u32u32 r48.x, r5.w
256[200cc0c3_00000019] mov.u32u32 r48.w, r6.y
257[641a041a_00123002] shrm r6.z, 2, r13.x, r4.z
258[641a041b_00123004] shrm r6.w, 4, r13.x, r4.z
259[641a843d_00123002] shrm r15.y, 2, r13.y, r4.z
260[641a843e_00123004] shrm r15.z, 4, r13.y, r4.z
261[40700031_00310033] mul.f r12.y, r12.w, r12.y
262[40700073_00730033] mul.f r28.w, r12.w, r28.w
263[00001000_00000000] (ss)nop
264[c0060039_04c2c03b] ldg.a.u32 r14.y, g[r2.w+(r7.y<<2)], 4
265[c006006f_04c2c07f] ldg.a.u32 r27.w, g[r2.w+(r15.w<<2)], 4
266[c0060074_04c2c081] ldg.a.u32 r29.x, g[r2.w+(r16.x<<2)], 4
267[c0060078_04c2c083] ldg.a.u32 r30.x, g[r2.w+(r16.y<<2)], 4
268[46d00018_201000d9] shl.b r6.x, r54.y, 16
269[471000d9_201000d9] ashr.b r54.y, r54.y, 16
270[43900016_10200034] and.b r5.z, r13.x, c8.x
271[200cc038_000000d1] mov.u32u32 r14.x, r52.y
272[200cc0d1_00000030] mov.u32u32 r52.y, r12.x
273[47100018_20100018] ashr.b r6.x, r6.x, 16
274[641a0434_00123006] shrm r13.x, 6, r13.x, r4.z
275[43900017_10200035] and.b r5.w, r13.y, c8.x
276[641a8435_00123006] shrm r13.y, 6, r13.y, r4.z
277[43900019_10200037] and.b r6.y, r13.w, c8.x
278[4070007c_007c0033] mul.f r31.x, r12.w, r31.x
279[42101018_00d90018] (ss)add.u r6.x, r6.x, r54.y
280[46d000d9_201000da] shl.b r54.y, r54.z, 16
281[471000d9_201000d9] ashr.b r54.y, r54.y, 16
282[471000da_201000da] ashr.b r54.z, r54.z, 16
283[641b043f_00123002] shrm r15.w, 2, r13.z, r4.z
284[641b0440_00123004] shrm r16.x, 4, r13.z, r4.z
285[641b8441_00123002] shrm r16.y, 2, r13.w, r4.z
286[40700033_00320033] mul.f r12.w, r12.w, r12.z
287[42181818_00d90018] (ss)(nop3) add.u r6.x, r6.x, r54.y
288[200cc0d9_00000018] mov.u32u32 r54.y, r6.x
289[300cc001_00000074] (sy)mov.u32u32 r0.y, r29.x
290[668b001c_00046039] dp2acc.mixed.low r7.x, r14.y, r5.z, r1.x
291[668b081d_0004606f] (nop1) dp2acc.mixed.low r7.y, r27.w, r5.z, r1.x
292[668b002d_00046001] dp2acc.mixed.low r11.y, r0.y, r5.z, r1.x
293[668b0039_401c6039] dp2acc.mixed.high r14.y, r14.y, r5.z, r7.x
294[200cc001_00000078] mov.u32u32 r0.y, r30.x
295[421010d9_00da00d9] (ss)add.u r54.y, r54.y, r54.z
296[46d000da_201000db] shl.b r54.z, r54.w, 16
297[471000da_201000da] ashr.b r54.z, r54.z, 16
298[471000db_201000db] ashr.b r54.w, r54.w, 16
299[421000d9_00da00d9] add.u r54.y, r54.y, r54.z
300[421000d9_00db00d9] add.u r54.y, r54.y, r54.w
301[46d000da_201000cc] shl.b r54.z, r51.x, 16
302[46d000db_201000dc] shl.b r54.w, r55.x, 16
303[471000da_201000da] ashr.b r54.z, r54.z, 16
304[471000cc_201000cc] ashr.b r51.x, r51.x, 16
305[471000db_201000db] ashr.b r54.w, r54.w, 16
306[471000dc_201000dc] ashr.b r55.x, r55.x, 16
307[421000d9_00db00d9] add.u r54.y, r54.y, r54.w
308[421000d9_00dc00d9] add.u r54.y, r54.y, r55.x
309[46d000db_201000cd] shl.b r54.w, r51.y, 16
310[421000d9_00da00d9] add.u r54.y, r54.y, r54.z
311[46d000dc_201000ce] shl.b r55.x, r51.z, 16
312[471000db_201000db] ashr.b r54.w, r54.w, 16
313[471000cd_201000cd] ashr.b r51.y, r51.y, 16
314[421000d9_00cc00d9] add.u r54.y, r54.y, r51.x
315[471000dc_201000dc] ashr.b r55.x, r55.x, 16
316[471000ce_201000ce] ashr.b r51.z, r51.z, 16
317[421000d9_00db00d9] add.u r54.y, r54.y, r54.w
318[46d000cc_201000d3] shl.b r51.x, r52.w, 16
319[421000d9_00cd00d9] add.u r54.y, r54.y, r51.y
320[46d000db_201000cf] shl.b r54.w, r51.w, 16
321[471000cc_201000cc] ashr.b r51.x, r51.x, 16
322[471000d3_201000d3] ashr.b r52.w, r52.w, 16
323[421000d9_00dc00d9] add.u r54.y, r54.y, r55.x
324[46d000cd_201000d4] shl.b r51.y, r53.x, 16
325[471000db_201000db] ashr.b r54.w, r54.w, 16
326[471000cf_201000cf] ashr.b r51.w, r51.w, 16
327[421000cc_00d300cc] add.u r51.x, r51.x, r52.w
328[421000d9_00ce00d9] add.u r54.y, r54.y, r51.z
329[471000cd_201000cd] ashr.b r51.y, r51.y, 16
330[471000d4_201000d4] ashr.b r53.x, r53.x, 16
331[46d000d3_201000d7] shl.b r52.w, r53.w, 16
332[421000d9_00db00d9] add.u r54.y, r54.y, r54.w
333[46d000ce_201000d5] shl.b r51.z, r53.y, 16
334[421000cc_00cd00cc] add.u r51.x, r51.x, r51.y
335[471000d3_201000d3] ashr.b r52.w, r52.w, 16
336[421000d9_00cf00d9] add.u r54.y, r54.y, r51.w
337[471000ce_201000ce] ashr.b r51.z, r51.z, 16
338[471000d5_201000d5] ashr.b r53.y, r53.y, 16
339[421000cc_00d400cc] add.u r51.x, r51.x, r53.x
340[46d000cf_201000d6] shl.b r51.w, r53.z, 16
341[421000cc_00ce00cc] add.u r51.x, r51.x, r51.z
342[471000d4_201000d7] ashr.b r53.x, r53.w, 16
343[471000cf_201000cf] ashr.b r51.w, r51.w, 16
344[471000d6_201000d6] ashr.b r53.z, r53.z, 16
345[421000cc_00d500cc] add.u r51.x, r51.x, r53.y
346[471000d7_201000de] ashr.b r53.w, r55.z, 16
347[421000cc_00cf00cc] add.u r51.x, r51.x, r51.w
348[471000d5_201000d8] ashr.b r53.y, r54.x, 16
349[421000cc_00d600cc] add.u r51.x, r51.x, r53.z
350[421000cc_00d300cc] add.u r51.x, r51.x, r52.w
351[471000d6_201000dd] ashr.b r53.z, r55.y, 16
352[421000cc_00d400cc] add.u r51.x, r51.x, r53.x
353[46d000d4_201000d8] shl.b r53.x, r54.x, 16
354[471000d4_201000d4] ashr.b r53.x, r53.x, 16
355[421000cc_00d400cc] add.u r51.x, r51.x, r53.x
356[421000cc_00d500cc] add.u r51.x, r51.x, r53.y
357[46d000d5_201000dd] shl.b r53.y, r55.y, 16
358[471000d5_201000d5] ashr.b r53.y, r53.y, 16
359[421000cc_00d500cc] add.u r51.x, r51.x, r53.y
360[421000cc_00d600cc] add.u r51.x, r51.x, r53.z
361[46d000d6_201000de] shl.b r53.z, r55.z, 16
362[471000d6_201000d6] ashr.b r53.z, r53.z, 16
363[421000cc_00d600cc] add.u r51.x, r51.x, r53.z
364[421000cc_00d700cc] add.u r51.x, r51.x, r53.w
365[46d000da_201000df] shl.b r54.z, r55.w, 16
366[46d000dc_201000c2] shl.b r55.x, r48.z, 16
367[46d000db_201000c0] shl.b r54.w, r48.x, 16
368[471000d3_201000df] ashr.b r52.w, r55.w, 16
369[471000d4_201000c0] ashr.b r53.x, r48.x, 16
370[46d000dd_201000c3] shl.b r55.y, r48.w, 16
371[471000d5_201000c2] ashr.b r53.y, r48.z, 16
372[471000de_201000d1] ashr.b r55.z, r52.y, 16
373[471000d6_201000c3] ashr.b r53.z, r48.w, 16
374[471000da_201000da] ashr.b r54.z, r54.z, 16
375[471000dc_201000dc] ashr.b r55.x, r55.x, 16
376[471000db_201000db] ashr.b r54.w, r54.w, 16
377[471000dd_201000dd] ashr.b r55.y, r55.y, 16
378[421000da_00d300da] add.u r54.z, r54.z, r52.w
379[421000da_00db00da] add.u r54.z, r54.z, r54.w
380[46d000d3_201000c4] shl.b r52.w, r49.x, 16
381[421000da_00d400da] add.u r54.z, r54.z, r53.x
382[471000db_201000c4] ashr.b r54.w, r49.x, 16
383[471000d3_201000d3] ashr.b r52.w, r52.w, 16
384[421000da_00dc00da] add.u r54.z, r54.z, r55.x
385[46d000d4_201000d0] shl.b r53.x, r52.x, 16
386[421000da_00d500da] add.u r54.z, r54.z, r53.y
387[471000dc_201000d0] ashr.b r55.x, r52.x, 16
388[471000d4_201000d4] ashr.b r53.x, r53.x, 16
389[421000da_00dd00da] add.u r54.z, r54.z, r55.y
390[421000da_00d600da] add.u r54.z, r54.z, r53.z
391[421000da_00d300da] add.u r54.z, r54.z, r52.w
392[46d000d6_201000d1] shl.b r53.z, r52.y, 16
393[421000da_00db00da] add.u r54.z, r54.z, r54.w
394[471000d6_201000d6] ashr.b r53.z, r53.z, 16
395[421000da_00d400da] add.u r54.z, r54.z, r53.x
396[421000da_00dc00da] add.u r54.z, r54.z, r55.x
397[668b006f_401d606f] dp2acc.mixed.high r27.w, r27.w, r5.z, r7.y
398[668b0074_402d6074] dp2acc.mixed.high r29.x, r29.x, r5.z, r11.y
399[668d0039_0039603a] dp2acc.mixed.low r14.y, r14.z, r6.z, r14.y
400[668b002e_00046001] dp2acc.mixed.low r11.z, r0.y, r5.z, r1.x
401[200cc001_00000078] mov.u32u32 r0.y, r30.x
402[668d006f_006f6070] dp2acc.mixed.low r27.w, r28.x, r6.z, r27.w
403[200cd0d7_00000038] (ss)mov.u32u32 r53.w, r14.x
404[668d003a_4039603a] dp2acc.mixed.high r14.z, r14.z, r6.z, r14.y
405[668b0078_402e6001] dp2acc.mixed.high r30.x, r0.y, r5.z, r11.z
406[668d0074_00746075] dp2acc.mixed.low r29.x, r29.y, r6.z, r29.x
407[668d0070_406f6070] dp2acc.mixed.high r28.x, r28.x, r6.z, r27.w
408[668d803a_003a603b] dp2acc.mixed.low r14.z, r14.w, r6.w, r14.z
409[668d0078_00786079] dp2acc.mixed.low r30.x, r30.y, r6.z, r30.x
410[46d010d5_201000d7] (ss)shl.b r53.y, r53.w, 16
411[471000dd_201000d7] ashr.b r55.y, r53.w, 16
412[471000d5_201000d5] ashr.b r53.y, r53.y, 16
413[421000da_00d500da] add.u r54.z, r54.z, r53.y
414[421000da_00dd00da] add.u r54.z, r54.z, r55.y
415[421000da_00d600da] add.u r54.z, r54.z, r53.z
416[421000da_00de00da] add.u r54.z, r54.z, r55.z
417[668d0075_40746075] dp2acc.mixed.high r29.y, r29.y, r6.z, r29.x
418[668d8070_00706071] dp2acc.mixed.low r28.x, r28.y, r6.w, r28.x
419[668d803b_403a603b] dp2acc.mixed.high r14.w, r14.w, r6.w, r14.z
420[668d0079_40786079] dp2acc.mixed.high r30.y, r30.y, r6.z, r30.x
421[668d8075_00756076] dp2acc.mixed.low r29.y, r29.z, r6.w, r29.y
422[668d8071_40706071] dp2acc.mixed.high r28.y, r28.y, r6.w, r28.x
423[669a003b_003b603c] dp2acc.mixed.low r14.w, r15.x, r13.x, r14.w
424[668d8079_0079607a] dp2acc.mixed.low r30.y, r30.z, r6.w, r30.y
425[668d8076_40756076] dp2acc.mixed.high r29.z, r29.z, r6.w, r29.y
426[43900018_10200036] and.b r6.x, r13.z, c8.x
427[669a003c_403b603c] dp2acc.mixed.high r15.x, r15.x, r13.x, r14.w
428[c0060038_04c2c03d] ldg.a.u32 r14.x, g[r2.w+(r7.z<<2)], 4
429[668d807a_4079607a] dp2acc.mixed.high r30.z, r30.z, r6.w, r30.y
430[c006001a_04c2c085] ldg.a.u32 r6.z, g[r2.w+(r16.z<<2)], 4
431[c006002d_04c2c087] ldg.a.u32 r11.y, g[r2.w+(r16.w<<2)], 4
432[669a0076_00766077] dp2acc.mixed.low r29.z, r29.w, r13.x, r29.z
433[669a0071_00716072] dp2acc.mixed.low r28.y, r28.z, r13.x, r28.y
434[641b0436_00123006] shrm r13.z, 6, r13.z, r4.z
435[669a007a_007a607b] dp2acc.mixed.low r30.z, r30.w, r13.x, r30.z
436[669a0077_40766077] dp2acc.mixed.high r29.w, r29.w, r13.x, r29.z
437[669a0072_40716072] dp2acc.mixed.high r28.z, r28.z, r13.x, r28.y
438[641b846f_00123004] shrm r27.w, 4, r13.w, r4.z
439[669a007b_407a607b] dp2acc.mixed.high r30.w, r30.w, r13.x, r30.z
440[641b8437_00123006] shrm r13.w, 6, r13.w, r4.z
441[300cc002_0000002d] (sy)mov.u32u32 r0.z, r11.y
442[668b803c_003c6038] dp2acc.mixed.low r15.x, r14.x, r5.w, r15.x
443[668b8872_0072601a] (nop1) dp2acc.mixed.low r28.z, r6.z, r5.w, r28.z
444[668b8077_00776002] dp2acc.mixed.low r29.w, r0.z, r5.w, r29.w
445[200cc002_0000002d] mov.u32u32 r0.z, r11.y
446[668b8038_403c6038] dp2acc.mixed.high r14.x, r14.x, r5.w, r15.x
447[668b881a_4072601a] (nop1) dp2acc.mixed.high r6.z, r6.z, r5.w, r28.z
448[668b802d_40776002] dp2acc.mixed.high r11.y, r0.z, r5.w, r29.w
449[c0060074_04c2c089] ldg.a.u32 r29.x, g[r2.w+(r17.x<<2)], 4
450[669e8038_00386039] dp2acc.mixed.low r14.x, r14.y, r15.y, r14.x
451[669e881a_001a601b] (nop1) dp2acc.mixed.low r6.z, r6.w, r15.y, r6.z
452[669e802d_002d602e] dp2acc.mixed.low r11.y, r11.z, r15.y, r11.y
453[669e8039_40386039] dp2acc.mixed.high r14.y, r14.y, r15.y, r14.x
454[669e881b_401a601b] (nop1) dp2acc.mixed.high r6.w, r6.w, r15.y, r6.z
455[669e802e_402d602e] dp2acc.mixed.high r11.z, r11.z, r15.y, r11.y
456[669f0039_0039603a] dp2acc.mixed.low r14.y, r14.z, r15.z, r14.y
457[669f081b_001b601c] (nop1) dp2acc.mixed.low r6.w, r7.x, r15.z, r6.w
458[669f002e_002e602f] dp2acc.mixed.low r11.z, r11.w, r15.z, r11.z
459[669f003a_4039603a] dp2acc.mixed.high r14.z, r14.z, r15.z, r14.y
460[669f081c_401b601c] (nop1) dp2acc.mixed.high r7.x, r7.x, r15.z, r6.w
461[669f002f_402e602f] dp2acc.mixed.high r11.w, r11.w, r15.z, r11.z
462[669a803a_003a603b] dp2acc.mixed.low r14.z, r14.w, r13.y, r14.z
463[669a881c_001c601d] (nop1) dp2acc.mixed.low r7.x, r7.y, r13.y, r7.x
464[669a802f_002f6030] dp2acc.mixed.low r11.w, r12.x, r13.y, r11.w
465[669a803b_403a603b] dp2acc.mixed.high r14.w, r14.w, r13.y, r14.z
466[669a881d_401c601d] (nop1) dp2acc.mixed.high r7.y, r7.y, r13.y, r7.x
467[669a8030_402f6030] dp2acc.mixed.high r12.x, r12.x, r13.y, r11.w
468[768b887b_007be074] (sy)(nop3) dp2acc.mixed.low r30.w, r29.x, r5.w, r30.w
469[668b8074_407b6074] dp2acc.mixed.high r29.x, r29.x, r5.w, r30.w
470[c0060078_04c2c03f] ldg.a.u32 r30.x, g[r2.w+(r7.w<<2)], 4
471[00000200_00000000] (rpt2)nop
472[669e8874_0074e075] (nop3) dp2acc.mixed.low r29.x, r29.y, r15.y, r29.x
473[669e8875_4074e075] (nop3) dp2acc.mixed.high r29.y, r29.y, r15.y, r29.x
474[669f0875_0075e076] (nop3) dp2acc.mixed.low r29.y, r29.z, r15.z, r29.y
475[669f0876_4075e076] (nop3) dp2acc.mixed.high r29.z, r29.z, r15.z, r29.y
476[669a8876_0076e077] (nop3) dp2acc.mixed.low r29.z, r29.w, r13.y, r29.z
477[669a8077_40766077] dp2acc.mixed.high r29.w, r29.w, r13.y, r29.z
478[768c083b_003be078] (sy)(nop3) dp2acc.mixed.low r14.w, r30.x, r6.x, r14.w
479[668c0078_403b6078] dp2acc.mixed.high r30.x, r30.x, r6.x, r14.w
480[c0060038_04c2c08b] ldg.a.u32 r14.x, g[r2.w+(r17.y<<2)], 4
481[00001000_00000000] (ss)nop
482[c0060042_04c2c08d] ldg.a.u32 r16.z, g[r2.w+(r17.z<<2)], 4
483[00000100_00000000] (rpt1)nop
484[669f8878_0078e079] (nop3) dp2acc.mixed.low r30.x, r30.y, r15.w, r30.x
485[669f8879_4078e079] (nop3) dp2acc.mixed.high r30.y, r30.y, r15.w, r30.x
486[66a00879_0079e07a] (nop3) dp2acc.mixed.low r30.y, r30.z, r16.x, r30.y
487[66a0087a_4079e07a] (nop3) dp2acc.mixed.high r30.z, r30.z, r16.x, r30.y
488[669b087a_007ae07b] (nop3) dp2acc.mixed.low r30.z, r30.w, r13.z, r30.z
489[669b007b_407a607b] dp2acc.mixed.high r30.w, r30.w, r13.z, r30.z
490[768c001d_001d6038] (sy)dp2acc.mixed.low r7.y, r14.x, r6.x, r7.y
491[200cc001_00000042] mov.u32u32 r0.y, r16.z
492[00000100_00000000] (rpt1)nop
493[668c0038_401d6038] dp2acc.mixed.high r14.x, r14.x, r6.x, r7.y
494[c006001a_04c2c08f] ldg.a.u32 r6.z, g[r2.w+(r17.w<<2)], 4
495[668c0030_00306001] dp2acc.mixed.low r12.x, r0.y, r6.x, r12.x
496[200cc001_00000042] mov.u32u32 r0.y, r16.z
497[00000000_00000000] nop
498[669f8838_00386039] (nop1) dp2acc.mixed.low r14.x, r14.y, r15.w, r14.x
499[668c0042_40306001] dp2acc.mixed.high r16.z, r0.y, r6.x, r12.x
500[c006002d_04c2c041] ldg.a.u32 r11.y, g[r2.w+(r8.x<<2)], 4
501[00000000_00000000] nop
502[669f8839_40386039] (nop1) dp2acc.mixed.high r14.y, r14.y, r15.w, r14.x
503[669f8842_00426043] (nop1) dp2acc.mixed.low r16.z, r16.w, r15.w, r16.z
504[66a00839_0039603a] (nop1) dp2acc.mixed.low r14.y, r14.z, r16.x, r14.y
505[669f8843_40426043] (nop1) dp2acc.mixed.high r16.w, r16.w, r15.w, r16.z
506[66a0083a_4039603a] (nop1) dp2acc.mixed.high r14.z, r14.z, r16.x, r14.y
507[66a00843_00436044] (nop1) dp2acc.mixed.low r16.w, r17.x, r16.x, r16.w
508[669b083a_003a603b] (nop1) dp2acc.mixed.low r14.z, r14.w, r13.z, r14.z
509[66a00844_40436044] (nop1) dp2acc.mixed.high r17.x, r17.x, r16.x, r16.w
510[669b083b_403a603b] (nop1) dp2acc.mixed.high r14.w, r14.w, r13.z, r14.z
511[669b0844_0044e045] (nop3) dp2acc.mixed.low r17.x, r17.y, r13.z, r17.x
512[669b0045_40446045] dp2acc.mixed.high r17.y, r17.y, r13.z, r17.x
513[768c0077_0077601a] (sy)dp2acc.mixed.low r29.w, r6.z, r6.x, r29.w
514[200cc002_0000002d] mov.u32u32 r0.z, r11.y
515[00000100_00000000] (rpt1)nop
516[668c001a_4077601a] dp2acc.mixed.high r6.z, r6.z, r6.x, r29.w
517[668c807b_007b6002] dp2acc.mixed.low r30.w, r0.z, r6.y, r30.w
518[200cc002_0000002d] mov.u32u32 r0.z, r11.y
519[00000000_00000000] nop
520[669f881a_001a601b] (nop1) dp2acc.mixed.low r6.z, r6.w, r15.w, r6.z
521[668c882d_407b6002] (nop1) dp2acc.mixed.high r11.y, r0.z, r6.y, r30.w
522[669f801b_401a601b] dp2acc.mixed.high r6.w, r6.w, r15.w, r6.z
523[c006003c_04c2c091] ldg.a.u32 r15.x, g[r2.w+(r18.x<<2)], 4
524[00001000_00000000] (ss)nop
525[c0060046_04c2c093] ldg.a.u32 r17.z, g[r2.w+(r18.y<<2)], 4
526[c0060074_04c2c095] ldg.a.u32 r29.x, g[r2.w+(r18.z<<2)], 4
527[c0060078_04c3c027] ldg.a.u32 r30.x, g[r3.w+(r4.w<<2)], 4
528[66a0882d_002d602e] (nop1) dp2acc.mixed.low r11.y, r11.z, r16.y, r11.y
529[66a0081b_001b601c] (nop1) dp2acc.mixed.low r6.w, r7.x, r16.x, r6.w
530[66a0882e_402d602e] (nop1) dp2acc.mixed.high r11.z, r11.z, r16.y, r11.y
531[66a0081c_401b601c] (nop1) dp2acc.mixed.high r7.x, r7.x, r16.x, r6.w
532[66b7882e_002e602f] (nop1) dp2acc.mixed.low r11.z, r11.w, r27.w, r11.z
533[669b081c_001c601d] (nop1) dp2acc.mixed.low r7.x, r7.y, r13.z, r7.x
534[66b7882f_402e602f] (nop1) dp2acc.mixed.high r11.w, r11.w, r27.w, r11.z
535[669b081d_401c601d] (nop1) dp2acc.mixed.high r7.y, r7.y, r13.z, r7.x
536[669b882f_002fe030] (nop3) dp2acc.mixed.low r11.w, r12.x, r13.w, r11.w
537[669b8030_402f6030] dp2acc.mixed.high r12.x, r12.x, r13.w, r11.w
538[768c803b_003b603c] (sy)dp2acc.mixed.low r14.w, r15.x, r6.y, r14.w
539[668c8045_00456046] dp2acc.mixed.low r17.y, r17.z, r6.y, r17.y
540[668c801d_001d6074] dp2acc.mixed.low r7.y, r29.x, r6.y, r7.y
541[43900038_10200078] and.b r14.x, r30.x, c8.x
542[668c803c_403b603c] dp2acc.mixed.high r15.x, r15.x, r6.y, r14.w
543[668c8046_40456046] dp2acc.mixed.high r17.z, r17.z, r6.y, r17.y
544[668c8074_401d6074] dp2acc.mixed.high r29.x, r29.x, r6.y, r7.y
545[c0060016_04c2c043] ldg.a.u32 r5.z, g[r2.w+(r8.y<<2)], 4
546[c006001a_04c2c097] ldg.a.u32 r6.z, g[r2.w+(r18.w<<2)], 4
547[00001000_00000000] (ss)nop
548[c006001e_04c2c099] ldg.a.u32 r7.z, g[r2.w+(r19.x<<2)], 4
549[43900039_10200079] and.b r14.y, r30.y, c8.x
550[66a0803c_003c603d] dp2acc.mixed.low r15.x, r15.y, r16.y, r15.x
551[66a08046_00466047] dp2acc.mixed.low r17.z, r17.w, r16.y, r17.z
552[66a08074_00746075] dp2acc.mixed.low r29.x, r29.y, r16.y, r29.x
553[643c8442_00123002] shrm r16.z, 2, r30.y, r4.z
554[66a0803d_403c603d] dp2acc.mixed.high r15.y, r15.y, r16.y, r15.x
555[66a08047_40466047] dp2acc.mixed.high r17.w, r17.w, r16.y, r17.z
556[66a08075_40746075] dp2acc.mixed.high r29.y, r29.y, r16.y, r29.x
557[643c043c_00123002] shrm r15.x, 2, r30.x, r4.z
558[66b7803d_003d603e] dp2acc.mixed.low r15.y, r15.z, r27.w, r15.y
559[66b78047_00476048] dp2acc.mixed.low r17.w, r18.x, r27.w, r17.w
560[66b78075_00756076] dp2acc.mixed.low r29.y, r29.z, r27.w, r29.y
561[643c8443_00123004] shrm r16.w, 4, r30.y, r4.z
562[66b7803e_403d603e] dp2acc.mixed.high r15.z, r15.z, r27.w, r15.y
563[66b78048_40476048] dp2acc.mixed.high r18.x, r18.x, r27.w, r17.w
564[66b78076_40756076] dp2acc.mixed.high r29.z, r29.z, r27.w, r29.y
565[643c043d_00123004] shrm r15.y, 4, r30.x, r4.z
566[669b803e_003e603f] dp2acc.mixed.low r15.z, r15.w, r13.w, r15.z
567[669b8048_00486049] dp2acc.mixed.low r18.x, r18.y, r13.w, r18.x
568[669b8076_00766077] dp2acc.mixed.low r29.z, r29.w, r13.w, r29.z
569[643c0478_00123006] shrm r30.x, 6, r30.x, r4.z
570[669b803f_403e603f] dp2acc.mixed.high r15.w, r15.w, r13.w, r15.z
571[669b8049_40486049] dp2acc.mixed.high r18.y, r18.y, r13.w, r18.x
572[669b8077_40766077] dp2acc.mixed.high r29.w, r29.w, r13.w, r29.z
573[c0060034_04c2c09b] ldg.a.u32 r13.x, g[r2.w+(r19.y<<2)], 4
574[643c8479_00123006] shrm r30.y, 6, r30.y, r4.z
575[4390003a_1020007a] and.b r14.z, r30.z, c8.x
576[643d0444_00123002] shrm r17.x, 2, r30.z, r4.z
577[643d0445_00123004] shrm r17.y, 4, r30.z, r4.z
578[643d047a_00123006] shrm r30.z, 6, r30.z, r4.z
579[4390003b_1020007b] and.b r14.w, r30.w, c8.x
580[643d8446_00123002] shrm r17.z, 2, r30.w, r4.z
581[643d8447_00123004] shrm r17.w, 4, r30.w, r4.z
582[643d847b_00123006] shrm r30.w, 6, r30.w, r4.z
583[769c003f_003f601a] (sy)dp2acc.mixed.low r15.w, r6.z, r14.x, r15.w
584[669c0049_0049601e] dp2acc.mixed.low r18.y, r7.z, r14.x, r18.y
585[669c0077_00776034] dp2acc.mixed.low r29.w, r13.x, r14.x, r29.w
586[200cc001_00000016] mov.u32u32 r0.y, r5.z
587[669c001a_403f601a] dp2acc.mixed.high r6.z, r6.z, r14.x, r15.w
588[c006003e_04c2c045] ldg.a.u32 r15.z, g[r2.w+(r8.z<<2)], 4
589[669c001e_4049601e] dp2acc.mixed.high r7.z, r7.z, r14.x, r18.y
590[c0060048_04c2c09d] ldg.a.u32 r18.x, g[r2.w+(r19.z<<2)], 4
591[00001000_00000000] (ss)nop
592[c006004c_04c2c09f] ldg.a.u32 r19.x, g[r2.w+(r19.w<<2)], 4
593[c006006f_04c2c0a1] ldg.a.u32 r27.w, g[r2.w+(r20.x<<2)], 4
594[669c0034_40776034] dp2acc.mixed.high r13.x, r13.x, r14.x, r29.w
595[c0060074_04c2c047] ldg.a.u32 r29.x, g[r2.w+(r8.w<<2)], 4
596[669c0030_00306001] dp2acc.mixed.low r12.x, r0.y, r14.x, r12.x
597[200cc001_00000016] mov.u32u32 r0.y, r5.z
598[669e001a_001a601b] dp2acc.mixed.low r6.z, r6.w, r15.x, r6.z
599[669e001e_001e601f] dp2acc.mixed.low r7.z, r7.w, r15.x, r7.z
600[669e0034_00346035] dp2acc.mixed.low r13.x, r13.y, r15.x, r13.x
601[669c0016_40306001] dp2acc.mixed.high r5.z, r0.y, r14.x, r12.x
602[669e001b_401a601b] dp2acc.mixed.high r6.w, r6.w, r15.x, r6.z
603[669e001f_401e601f] dp2acc.mixed.high r7.w, r7.w, r15.x, r7.z
604[669e0035_40346035] dp2acc.mixed.high r13.y, r13.y, r15.x, r13.x
605[669e0016_00166017] dp2acc.mixed.low r5.z, r5.w, r15.x, r5.z
606[669e801b_001b601c] dp2acc.mixed.low r6.w, r7.x, r15.y, r6.w
607[669e801f_001f6020] dp2acc.mixed.low r7.w, r8.x, r15.y, r7.w
608[669e8035_00356036] dp2acc.mixed.low r13.y, r13.z, r15.y, r13.y
609[669e0017_40166017] dp2acc.mixed.high r5.w, r5.w, r15.x, r5.z
610[669e801c_401b601c] dp2acc.mixed.high r7.x, r7.x, r15.y, r6.w
611[669e8020_401f6020] dp2acc.mixed.high r8.x, r8.x, r15.y, r7.w
612[669e8036_40356036] dp2acc.mixed.high r13.z, r13.z, r15.y, r13.y
613[669e8017_00176018] dp2acc.mixed.low r5.w, r6.x, r15.y, r5.w
614[66bc001c_001c601d] dp2acc.mixed.low r7.x, r7.y, r30.x, r7.x
615[66bc0020_00206021] dp2acc.mixed.low r8.x, r8.y, r30.x, r8.x
616[66bc0036_00366037] dp2acc.mixed.low r13.z, r13.w, r30.x, r13.z
617[669e8018_40176018] dp2acc.mixed.high r6.x, r6.x, r15.y, r5.w
618[66bc001d_401c601d] dp2acc.mixed.high r7.y, r7.y, r30.x, r7.x
619[66bc0021_40206021] dp2acc.mixed.high r8.y, r8.y, r30.x, r8.x
620[66bc0037_40366037] dp2acc.mixed.high r13.w, r13.w, r30.x, r13.z
621[66bc0818_0018e019] (nop3) dp2acc.mixed.low r6.x, r6.y, r30.x, r6.x
622[66bc0019_40186019] dp2acc.mixed.high r6.y, r6.y, r30.x, r6.x
623[769c801d_001d6048] (sy)dp2acc.mixed.low r7.y, r18.x, r14.y, r7.y
624[669c8021_0021604c] dp2acc.mixed.low r8.y, r19.x, r14.y, r8.y
625[200cc002_0000006f] mov.u32u32 r0.z, r27.w
626[669c8019_0019603e] dp2acc.mixed.low r6.y, r15.z, r14.y, r6.y
627[669c8048_401d6048] dp2acc.mixed.high r18.x, r18.x, r14.y, r7.y
628[669c804c_4021604c] dp2acc.mixed.high r19.x, r19.x, r14.y, r8.y
629[669c8037_00376002] dp2acc.mixed.low r13.w, r0.z, r14.y, r13.w
630[669c803e_4019603e] dp2acc.mixed.high r15.z, r15.z, r14.y, r6.y
631[c0060016_04c2c0a3] ldg.a.u32 r5.z, g[r2.w+(r20.y<<2)], 4
632[c006001a_04c2c0a5] ldg.a.u32 r6.z, g[r2.w+(r20.z<<2)], 4
633[c006001e_04c2c0a7] ldg.a.u32 r7.z, g[r2.w+(r20.w<<2)], 4
634[c006002d_04c2c049] ldg.a.u32 r11.y, g[r2.w+(r9.x<<2)], 4
635[200cc002_0000006f] mov.u32u32 r0.z, r27.w
636[66a10048_00486049] dp2acc.mixed.low r18.x, r18.y, r16.z, r18.x
637[66a1004c_004c604d] dp2acc.mixed.low r19.x, r19.y, r16.z, r19.x
638[66a1003e_003e603f] dp2acc.mixed.low r15.z, r15.w, r16.z, r15.z
639[669c806f_40376002] dp2acc.mixed.high r27.w, r0.z, r14.y, r13.w
640[c0060034_04c2c0a9] ldg.a.u32 r13.x, g[r2.w+(r21.x<<2)], 4
641[66a10049_40486049] dp2acc.mixed.high r18.y, r18.y, r16.z, r18.x
642[66a1004d_404c604d] dp2acc.mixed.high r19.y, r19.y, r16.z, r19.x
643[66a1003f_403e603f] dp2acc.mixed.high r15.w, r15.w, r16.z, r15.z
644[66a1006f_006f6070] dp2acc.mixed.low r27.w, r28.x, r16.z, r27.w
645[66a18049_0049604a] dp2acc.mixed.low r18.y, r18.z, r16.w, r18.y
646[66a1804d_004d604e] dp2acc.mixed.low r19.y, r19.z, r16.w, r19.y
647[66a1803f_003f6040] dp2acc.mixed.low r15.w, r16.x, r16.w, r15.w
648[66a10070_406f6070] dp2acc.mixed.high r28.x, r28.x, r16.z, r27.w
649[66a1804a_4049604a] dp2acc.mixed.high r18.z, r18.z, r16.w, r18.y
650[66a1804e_404d604e] dp2acc.mixed.high r19.z, r19.z, r16.w, r19.y
651[66a18040_403f6040] dp2acc.mixed.high r16.x, r16.x, r16.w, r15.w
652[c006003c_04c2c0ab] ldg.a.u32 r15.x, g[r2.w+(r21.y<<2)], 4
653[66a18070_00706071] dp2acc.mixed.low r28.x, r28.y, r16.w, r28.x
654[66bc804a_004a604b] dp2acc.mixed.low r18.z, r18.w, r30.y, r18.z
655[66bc804e_004e604f] dp2acc.mixed.low r19.z, r19.w, r30.y, r19.z
656[66bc8040_00406041] dp2acc.mixed.low r16.x, r16.y, r30.y, r16.x
657[66a18071_40706071] dp2acc.mixed.high r28.y, r28.y, r16.w, r28.x
658[66bc804b_404a604b] dp2acc.mixed.high r18.w, r18.w, r30.y, r18.z
659[66bc804f_404e604f] dp2acc.mixed.high r19.w, r19.w, r30.y, r19.z
660[66bc8041_40406041] dp2acc.mixed.high r16.y, r16.y, r30.y, r16.x
661[66bc8071_0071e072] (nop2) dp2acc.mixed.low r28.y, r28.z, r30.y, r28.y
662[669d0041_00416074] dp2acc.mixed.low r16.y, r29.x, r14.z, r16.y
663[66bc8072_4071e072] (nop2) dp2acc.mixed.high r28.z, r28.z, r30.y, r28.y
664[669d0074_40416074] dp2acc.mixed.high r29.x, r29.x, r14.z, r16.y
665[c0060040_04c2c0ad] ldg.a.u32 r16.x, g[r2.w+(r21.z<<2)], 4
666[00000200_00000000] (rpt2)nop
667[66a20874_0074e075] (nop3) dp2acc.mixed.low r29.x, r29.y, r17.x, r29.x
668[66a20875_4074e075] (nop3) dp2acc.mixed.high r29.y, r29.y, r17.x, r29.x
669[66a28875_0075e076] (nop3) dp2acc.mixed.low r29.y, r29.z, r17.y, r29.y
670[66a28876_4075e076] (nop3) dp2acc.mixed.high r29.z, r29.z, r17.y, r29.y
671[66bd0876_0076e077] (nop3) dp2acc.mixed.low r29.z, r29.w, r30.z, r29.z
672[66bd0077_40766077] dp2acc.mixed.high r29.w, r29.w, r30.z, r29.z
673[300cc001_0000001e] (sy)mov.u32u32 r0.y, r7.z
674[669d004b_004b6016] dp2acc.mixed.low r18.w, r5.z, r14.z, r18.w
675[669d004f_004f601a] dp2acc.mixed.low r19.w, r6.z, r14.z, r19.w
676[200cc002_0000002d] mov.u32u32 r0.z, r11.y
677[669d0072_00726001] dp2acc.mixed.low r28.z, r0.y, r14.z, r28.z
678[200cc001_0000001e] mov.u32u32 r0.y, r7.z
679[669d0016_404b6016] dp2acc.mixed.high r5.z, r5.z, r14.z, r18.w
680[669d001a_404f601a] dp2acc.mixed.high r6.z, r6.z, r14.z, r19.w
681[669d8077_00776002] dp2acc.mixed.low r29.w, r0.z, r14.w, r29.w
682[669d001e_40726001] dp2acc.mixed.high r7.z, r0.y, r14.z, r28.z
683[66a20016_00166017] dp2acc.mixed.low r5.z, r5.w, r17.x, r5.z
684[66a2001a_001a601b] dp2acc.mixed.low r6.z, r6.w, r17.x, r6.z
685[200cc002_0000002d] mov.u32u32 r0.z, r11.y
686[66a2001e_001e601f] dp2acc.mixed.low r7.z, r7.w, r17.x, r7.z
687[66a20017_40166017] dp2acc.mixed.high r5.w, r5.w, r17.x, r5.z
688[66a2001b_401a601b] dp2acc.mixed.high r6.w, r6.w, r17.x, r6.z
689[669d802d_40776002] dp2acc.mixed.high r11.y, r0.z, r14.w, r29.w
690[66a2001f_401e601f] dp2acc.mixed.high r7.w, r7.w, r17.x, r7.z
691[66a28017_00176018] dp2acc.mixed.low r5.w, r6.x, r17.y, r5.w
692[66a2801b_001b601c] dp2acc.mixed.low r6.w, r7.x, r17.y, r6.w
693[66a3002d_002d602e] dp2acc.mixed.low r11.y, r11.z, r17.z, r11.y
694[66a2801f_001f6020] dp2acc.mixed.low r7.w, r8.x, r17.y, r7.w
695[66a28018_40176018] dp2acc.mixed.high r6.x, r6.x, r17.y, r5.w
696[66a2801c_401b601c] dp2acc.mixed.high r7.x, r7.x, r17.y, r6.w
697[66a3002e_402d602e] dp2acc.mixed.high r11.z, r11.z, r17.z, r11.y
698[66a28020_401f6020] dp2acc.mixed.high r8.x, r8.x, r17.y, r7.w
699[66bd0018_00186019] dp2acc.mixed.low r6.x, r6.y, r30.z, r6.x
700[66bd001c_001c601d] dp2acc.mixed.low r7.x, r7.y, r30.z, r7.x
701[66a3802e_002e602f] dp2acc.mixed.low r11.z, r11.w, r17.w, r11.z
702[66bd0020_00206021] dp2acc.mixed.low r8.x, r8.y, r30.z, r8.x
703[66bd0019_40186019] dp2acc.mixed.high r6.y, r6.y, r30.z, r6.x
704[66bd001d_401c601d] dp2acc.mixed.high r7.y, r7.y, r30.z, r7.x
705[66a3802f_402e602f] dp2acc.mixed.high r11.w, r11.w, r17.w, r11.z
706[66bd0021_40206021] dp2acc.mixed.high r8.y, r8.y, r30.z, r8.x
707[669d8019_00196034] dp2acc.mixed.low r6.y, r13.x, r14.w, r6.y
708[669d801d_001d603c] dp2acc.mixed.low r7.y, r15.x, r14.w, r7.y
709[66bd802f_002f6030] dp2acc.mixed.low r11.w, r12.x, r30.w, r11.w
710[669d8021_00216040] dp2acc.mixed.low r8.y, r16.x, r14.w, r8.y
711[669d8034_40196034] dp2acc.mixed.high r13.x, r13.x, r14.w, r6.y
712[669d803c_401d603c] dp2acc.mixed.high r15.x, r15.x, r14.w, r7.y
713[66bd8030_402f6030] dp2acc.mixed.high r12.x, r12.x, r30.w, r11.w
714[669d8040_40216040] dp2acc.mixed.high r16.x, r16.x, r14.w, r8.y
715[66a30034_00346035] dp2acc.mixed.low r13.x, r13.y, r17.z, r13.x
716[66a3083c_003c603d] (nop1) dp2acc.mixed.low r15.x, r15.y, r17.z, r15.x
717[66a30040_00406041] dp2acc.mixed.low r16.x, r16.y, r17.z, r16.x
718[66a30035_40346035] dp2acc.mixed.high r13.y, r13.y, r17.z, r13.x
719[66a3083d_403c603d] (nop1) dp2acc.mixed.high r15.y, r15.y, r17.z, r15.x
720[66a30041_40406041] dp2acc.mixed.high r16.y, r16.y, r17.z, r16.x
721[66a38035_00356036] dp2acc.mixed.low r13.y, r13.z, r17.w, r13.y
722[66a3883d_003d603e] (nop1) dp2acc.mixed.low r15.y, r15.z, r17.w, r15.y
723[66a38041_00416042] dp2acc.mixed.low r16.y, r16.z, r17.w, r16.y
724[66a38036_40356036] dp2acc.mixed.high r13.z, r13.z, r17.w, r13.y
725[66a3883e_403d603e] (nop1) dp2acc.mixed.high r15.z, r15.z, r17.w, r15.y
726[66a38042_40416042] dp2acc.mixed.high r16.z, r16.z, r17.w, r16.y
727[c0060044_04c3c029] ldg.a.u32 r17.x, g[r3.w+(r5.x<<2)], 4
728[c0060048_04c2c04b] ldg.a.u32 r18.x, g[r2.w+(r9.y<<2)], 4
729[c006004c_04c2c0af] ldg.a.u32 r19.x, g[r2.w+(r21.w<<2)], 4
730[c0060050_04c2c0b1] ldg.a.u32 r20.x, g[r2.w+(r22.x<<2)], 4
731[00001000_00000000] (ss)nop
732[c0060054_04c2c0b3] ldg.a.u32 r21.x, g[r2.w+(r22.y<<2)], 4
733[c0060076_04c2c04d] ldg.a.u32 r29.z, g[r2.w+(r9.z<<2)], 4
734[c0060016_04c2c0b5] ldg.a.u32 r5.z, g[r2.w+(r22.z<<2)], 4
735[c006001a_04c2c0b7] ldg.a.u32 r6.z, g[r2.w+(r22.w<<2)], 4
736[c006001e_04c2c0b9] ldg.a.u32 r7.z, g[r2.w+(r23.x<<2)], 4
737[c0060022_04c2c04f] ldg.a.u32 r8.z, g[r2.w+(r9.w<<2)], 4
738[66bd8036_00366037] dp2acc.mixed.low r13.z, r13.w, r30.w, r13.z
739[66bd803e_003e603f] dp2acc.mixed.low r15.z, r15.w, r30.w, r15.z
740[66bd8842_00426043] (nop1) dp2acc.mixed.low r16.z, r16.w, r30.w, r16.z
741[66bd8037_40366037] dp2acc.mixed.high r13.w, r13.w, r30.w, r13.z
742[66bd803f_403e603f] dp2acc.mixed.high r15.w, r15.w, r30.w, r15.z
743[66bd8043_40426043] dp2acc.mixed.high r16.w, r16.w, r30.w, r16.z
744[5390006f_10200044] (sy)and.b r27.w, r17.x, c8.x
745[64220474_00123002] shrm r29.x, 2, r17.x, r4.z
746[64220475_00123004] shrm r29.y, 4, r17.x, r4.z
747[64220444_00123006] shrm r17.x, 6, r17.x, r4.z
748[66b78030_00306048] dp2acc.mixed.low r12.x, r18.x, r27.w, r12.x
749[66b78037_0037604c] dp2acc.mixed.low r13.w, r19.x, r27.w, r13.w
750[66b7803f_003f6050] dp2acc.mixed.low r15.w, r20.x, r27.w, r15.w
751[43900070_10200045] and.b r28.x, r17.y, c8.x
752[66b78048_40306048] dp2acc.mixed.high r18.x, r18.x, r27.w, r12.x
753[c006002d_04c2c0bb] ldg.a.u32 r11.y, g[r2.w+(r23.y<<2)], 4
754[66b7804c_4037604c] dp2acc.mixed.high r19.x, r19.x, r27.w, r13.w
755[c0060034_04c2c0bd] ldg.a.u32 r13.x, g[r2.w+(r23.z<<2)], 4
756[c0060038_04c2c0bf] ldg.a.u32 r14.x, g[r2.w+(r23.w<<2)], 4
757[66b78050_403f6050] dp2acc.mixed.high r20.x, r20.x, r27.w, r15.w
758[c006003c_04c2c051] ldg.a.u32 r15.x, g[r2.w+(r10.x<<2)], 4
759[66b78043_00436054] dp2acc.mixed.low r16.w, r21.x, r27.w, r16.w
760[66ba0048_00486049] dp2acc.mixed.low r18.x, r18.y, r29.x, r18.x
761[66ba004c_004c604d] dp2acc.mixed.low r19.x, r19.y, r29.x, r19.x
762[66ba0050_00506051] dp2acc.mixed.low r20.x, r20.y, r29.x, r20.x
763[66b78054_40436054] dp2acc.mixed.high r21.x, r21.x, r27.w, r16.w
764[c0060040_04c2c0c1] ldg.a.u32 r16.x, g[r2.w+(r24.x<<2)], 4
765[66ba0049_40486049] dp2acc.mixed.high r18.y, r18.y, r29.x, r18.x
766[66ba004d_404c604d] dp2acc.mixed.high r19.y, r19.y, r29.x, r19.x
767[66ba0051_40506051] dp2acc.mixed.high r20.y, r20.y, r29.x, r20.x
768[66ba0054_00546055] dp2acc.mixed.low r21.x, r21.y, r29.x, r21.x
769[66ba8049_0049604a] dp2acc.mixed.low r18.y, r18.z, r29.y, r18.y
770[66ba804d_004d604e] dp2acc.mixed.low r19.y, r19.z, r29.y, r19.y
771[66ba8051_00516052] dp2acc.mixed.low r20.y, r20.z, r29.y, r20.y
772[66ba0055_40546055] dp2acc.mixed.high r21.y, r21.y, r29.x, r21.x
773[66ba804a_4049604a] dp2acc.mixed.high r18.z, r18.z, r29.y, r18.y
774[66ba804e_404d604e] dp2acc.mixed.high r19.z, r19.z, r29.y, r19.y
775[66ba8052_40516052] dp2acc.mixed.high r20.z, r20.z, r29.y, r20.y
776[66ba8055_00556056] dp2acc.mixed.low r21.y, r21.z, r29.y, r21.y
777[66a2004a_004a604b] dp2acc.mixed.low r18.z, r18.w, r17.x, r18.z
778[66a2004e_004e604f] dp2acc.mixed.low r19.z, r19.w, r17.x, r19.z
779[66a20052_00526053] dp2acc.mixed.low r20.z, r20.w, r17.x, r20.z
780[66ba8056_40556056] dp2acc.mixed.high r21.z, r21.z, r29.y, r21.y
781[66a2004b_404a604b] dp2acc.mixed.high r18.w, r18.w, r17.x, r18.z
782[66a2004f_404e604f] dp2acc.mixed.high r19.w, r19.w, r17.x, r19.z
783[66a20053_40526053] dp2acc.mixed.high r20.w, r20.w, r17.x, r20.z
784[66a20056_00566057] dp2acc.mixed.low r21.z, r21.w, r17.x, r21.z
785[66b8004b_004b6076] dp2acc.mixed.low r18.w, r29.z, r28.x, r18.w
786[66b8004f_004f6016] dp2acc.mixed.low r19.w, r5.z, r28.x, r19.w
787[66b80053_0053601a] dp2acc.mixed.low r20.w, r6.z, r28.x, r20.w
788[66a20057_40566057] dp2acc.mixed.high r21.w, r21.w, r17.x, r21.z
789[66b80076_404b6076] dp2acc.mixed.high r29.z, r29.z, r28.x, r18.w
790[c0060048_04c2c0c3] ldg.a.u32 r18.x, g[r2.w+(r24.y<<2)], 4
791[66b80016_404f6016] dp2acc.mixed.high r5.z, r5.z, r28.x, r19.w
792[c006004c_04c2c0c5] ldg.a.u32 r19.x, g[r2.w+(r24.z<<2)], 4
793[66b8001a_4053601a] dp2acc.mixed.high r6.z, r6.z, r28.x, r20.w
794[c0060050_04c3c02b] ldg.a.u32 r20.x, g[r3.w+(r5.y<<2)], 4
795[66b80057_0057601e] dp2acc.mixed.low r21.w, r7.z, r28.x, r21.w
796[6422847a_00123002] shrm r30.z, 2, r17.y, r4.z
797[6422847b_00123004] shrm r30.w, 4, r17.y, r4.z
798[64228445_00123006] shrm r17.y, 6, r17.y, r4.z
799[66b8001e_4057601e] dp2acc.mixed.high r7.z, r7.z, r28.x, r21.w
800[c0060054_04c2c053] ldg.a.u32 r21.x, g[r2.w+(r10.y<<2)], 4
801[c0060058_04c2c0c7] ldg.a.u32 r22.x, g[r2.w+(r24.w<<2)], 4
802[00001000_00000000] (ss)nop
803[c006005c_04c2c0c9] ldg.a.u32 r23.x, g[r2.w+(r25.x<<2)], 4
804[c0060060_04c2c0cb] ldg.a.u32 r24.x, g[r2.w+(r25.y<<2)], 4
805[66bd0076_00766077] dp2acc.mixed.low r29.z, r29.w, r30.z, r29.z
806[66bd0016_00166017] dp2acc.mixed.low r5.z, r5.w, r30.z, r5.z
807[66bd001a_001a601b] dp2acc.mixed.low r6.z, r6.w, r30.z, r6.z
808[66bd001e_001e601f] dp2acc.mixed.low r7.z, r7.w, r30.z, r7.z
809[66bd0077_40766077] dp2acc.mixed.high r29.w, r29.w, r30.z, r29.z
810[66bd0017_40166017] dp2acc.mixed.high r5.w, r5.w, r30.z, r5.z
811[66bd001b_401a601b] dp2acc.mixed.high r6.w, r6.w, r30.z, r6.z
812[66bd001f_401e601f] dp2acc.mixed.high r7.w, r7.w, r30.z, r7.z
813[66bd8077_00776078] dp2acc.mixed.low r29.w, r30.x, r30.w, r29.w
814[66bd8017_00176018] dp2acc.mixed.low r5.w, r6.x, r30.w, r5.w
815[66bd801b_001b601c] dp2acc.mixed.low r6.w, r7.x, r30.w, r6.w
816[66bd801f_001f6020] dp2acc.mixed.low r7.w, r8.x, r30.w, r7.w
817[66bd8078_40776078] dp2acc.mixed.high r30.x, r30.x, r30.w, r29.w
818[66bd8018_40176018] dp2acc.mixed.high r6.x, r6.x, r30.w, r5.w
819[66bd801c_401b601c] dp2acc.mixed.high r7.x, r7.x, r30.w, r6.w
820[66bd8020_401f6020] dp2acc.mixed.high r8.x, r8.x, r30.w, r7.w
821[66a28078_00786079] dp2acc.mixed.low r30.x, r30.y, r17.y, r30.x
822[66a28018_00186019] dp2acc.mixed.low r6.x, r6.y, r17.y, r6.x
823[66a2801c_001c601d] dp2acc.mixed.low r7.x, r7.y, r17.y, r7.x
824[66a28020_00206021] dp2acc.mixed.low r8.x, r8.y, r17.y, r8.x
825[43900071_10200046] and.b r28.y, r17.z, c8.x
826[66a28079_40786079] dp2acc.mixed.high r30.y, r30.y, r17.y, r30.x
827[66a28019_40186019] dp2acc.mixed.high r6.y, r6.y, r17.y, r6.x
828[66a2801d_401c601d] dp2acc.mixed.high r7.y, r7.y, r17.y, r7.x
829[66a28021_40206021] dp2acc.mixed.high r8.y, r8.y, r17.y, r8.x
830[66b88079_00796022] dp2acc.mixed.low r30.y, r8.z, r28.y, r30.y
831[6423047d_00123002] shrm r31.y, 2, r17.z, r4.z
832[6423047e_00123004] shrm r31.z, 4, r17.z, r4.z
833[64230446_00123006] shrm r17.z, 6, r17.z, r4.z
834[66b88022_40796022] dp2acc.mixed.high r8.z, r8.z, r28.y, r30.y
835[c0060076_04c2c055] ldg.a.u32 r29.z, g[r2.w+(r10.z<<2)], 4
836[43900072_10200047] and.b r28.z, r17.w, c8.x
837[6423847f_00123002] shrm r31.w, 2, r17.w, r4.z
838[64238401_00123004] shrm r0.y, 4, r17.w, r4.z
839[66be8022_00226023] dp2acc.mixed.low r8.z, r8.w, r31.y, r8.z
840[64238447_0012b006] (nop2) shrm r17.w, 6, r17.w, r4.z
841[66be8823_4022e023] (nop3) dp2acc.mixed.high r8.w, r8.w, r31.y, r8.z
842[66bf0823_0023e024] (nop3) dp2acc.mixed.low r8.w, r9.x, r31.z, r8.w
843[66bf0824_4023e024] (nop3) dp2acc.mixed.high r9.x, r9.x, r31.z, r8.w
844[66a30824_0024e025] (nop3) dp2acc.mixed.low r9.x, r9.y, r17.z, r9.x
845[66a30025_40246025] dp2acc.mixed.high r9.y, r9.y, r17.z, r9.x
846[300cc002_0000002d] (sy)mov.u32u32 r0.z, r11.y
847[66b8801d_001d6034] dp2acc.mixed.low r7.y, r13.x, r28.y, r7.y
848[66b88021_00216038] dp2acc.mixed.low r8.y, r14.x, r28.y, r8.y
849[200cc00d_00000040] mov.u32u32 r3.y, r16.x
850[66b88019_00196002] dp2acc.mixed.low r6.y, r0.z, r28.y, r6.y
851[200cc002_0000002d] mov.u32u32 r0.z, r11.y
852[66b88034_401d6034] dp2acc.mixed.high r13.x, r13.x, r28.y, r7.y
853[66b88038_40216038] dp2acc.mixed.high r14.x, r14.x, r28.y, r8.y
854[66b90025_0025603c] dp2acc.mixed.low r9.y, r15.x, r28.z, r9.y
855[66b8802d_40196002] dp2acc.mixed.high r11.y, r0.z, r28.y, r6.y
856[66be8034_00346035] dp2acc.mixed.low r13.x, r13.y, r31.y, r13.x
857[66be8038_00386039] dp2acc.mixed.low r14.x, r14.y, r31.y, r14.x
858[66b9003c_4025603c] dp2acc.mixed.high r15.x, r15.x, r28.z, r9.y
859[66be802d_002d602e] dp2acc.mixed.low r11.y, r11.z, r31.y, r11.y
860[66be8035_40346035] dp2acc.mixed.high r13.y, r13.y, r31.y, r13.x
861[66be8039_40386039] dp2acc.mixed.high r14.y, r14.y, r31.y, r14.x
862[66bf803c_003c603d] dp2acc.mixed.low r15.x, r15.y, r31.w, r15.x
863[66be802e_402d602e] dp2acc.mixed.high r11.z, r11.z, r31.y, r11.y
864[66bf0035_00356036] dp2acc.mixed.low r13.y, r13.z, r31.z, r13.y
865[66bf0039_0039603a] dp2acc.mixed.low r14.y, r14.z, r31.z, r14.y
866[66bf803d_403c603d] dp2acc.mixed.high r15.y, r15.y, r31.w, r15.x
867[66bf002e_002e602f] dp2acc.mixed.low r11.z, r11.w, r31.z, r11.z
868[66bf0036_40356036] dp2acc.mixed.high r13.z, r13.z, r31.z, r13.y
869[66bf003a_4039603a] dp2acc.mixed.high r14.z, r14.z, r31.z, r14.y
870[6680803d_003d603e] dp2acc.mixed.low r15.y, r15.z, r0.y, r15.y
871[66bf002f_402e602f] dp2acc.mixed.high r11.w, r11.w, r31.z, r11.z
872[66a30036_00366037] dp2acc.mixed.low r13.z, r13.w, r17.z, r13.z
873[66a3003a_003a603b] dp2acc.mixed.low r14.z, r14.w, r17.z, r14.z
874[4390006f_10200050] and.b r27.w, r20.x, c8.x
875[66a3002f_002f6030] dp2acc.mixed.low r11.w, r12.x, r17.z, r11.w
876[66a30037_40366037] dp2acc.mixed.high r13.w, r13.w, r17.z, r13.z
877[66a3003b_403a603b] dp2acc.mixed.high r14.w, r14.w, r17.z, r14.z
878[64280474_00123002] shrm r29.x, 2, r20.x, r4.z
879[66a30030_402f6030] dp2acc.mixed.high r12.x, r12.x, r17.z, r11.w
880[66b90037_00376048] dp2acc.mixed.low r13.w, r18.x, r28.z, r13.w
881[66b9003b_003b604c] dp2acc.mixed.low r14.w, r19.x, r28.z, r14.w
882[64280475_00123004] shrm r29.y, 4, r20.x, r4.z
883[66b90030_0030600d] dp2acc.mixed.low r12.x, r3.y, r28.z, r12.x
884[200cc00d_00000040] mov.u32u32 r3.y, r16.x
885[66b90048_40376048] dp2acc.mixed.high r18.x, r18.x, r28.z, r13.w
886[66b9004c_403b604c] dp2acc.mixed.high r19.x, r19.x, r28.z, r14.w
887[43900070_10200051] and.b r28.x, r20.y, c8.x
888[66b90040_4030600d] dp2acc.mixed.high r16.x, r3.y, r28.z, r12.x
889[c006000d_04c2c0cd] ldg.a.u32 r3.y, g[r2.w+(r25.z<<2)], 4
890[66bf8048_00486049] dp2acc.mixed.low r18.x, r18.y, r31.w, r18.x
891[66bf804c_004c604d] dp2acc.mixed.low r19.x, r19.y, r31.w, r19.x
892[6428847a_00123002] shrm r30.z, 2, r20.y, r4.z
893[66bf8040_00406041] dp2acc.mixed.low r16.x, r16.y, r31.w, r16.x
894[66bf8049_40486049] dp2acc.mixed.high r18.y, r18.y, r31.w, r18.x
895[66bf804d_404c604d] dp2acc.mixed.high r19.y, r19.y, r31.w, r19.x
896[6428847b_00123004] shrm r30.w, 4, r20.y, r4.z
897[66bf8041_40406041] dp2acc.mixed.high r16.y, r16.y, r31.w, r16.x
898[66808049_0049604a] dp2acc.mixed.low r18.y, r18.z, r0.y, r18.y
899[6680804d_004d604e] dp2acc.mixed.low r19.y, r19.z, r0.y, r19.y
900[43900071_10200052] and.b r28.y, r20.z, c8.x
901[66808041_00416042] dp2acc.mixed.low r16.y, r16.z, r0.y, r16.y
902[6429047d_00123002] shrm r31.y, 2, r20.z, r4.z
903[6680803e_403d603e] dp2acc.mixed.high r15.z, r15.z, r0.y, r15.y
904[6429047e_00123004] shrm r31.z, 4, r20.z, r4.z
905[64280450_00123006] shrm r20.x, 6, r20.x, r4.z
906[43900072_10200053] and.b r28.z, r20.w, c8.x
907[64288451_00123006] shrm r20.y, 6, r20.y, r4.z
908[6429847f_00123002] shrm r31.w, 2, r20.w, r4.z
909[6680804a_4049604a] dp2acc.mixed.high r18.z, r18.z, r0.y, r18.y
910[6680804e_404d604e] dp2acc.mixed.high r19.z, r19.z, r0.y, r19.y
911[66808042_40416042] dp2acc.mixed.high r16.z, r16.z, r0.y, r16.y
912[64290452_00123006] shrm r20.z, 6, r20.z, r4.z
913[64298401_00123004] shrm r0.y, 4, r20.w, r4.z
914[64298453_00123006] shrm r20.w, 6, r20.w, r4.z
915[c0060011_04c2c0cf] ldg.a.u32 r4.y, g[r2.w+(r25.w<<2)], 4
916[c0060015_04c2c0d1] ldg.a.u32 r5.y, g[r2.w+(r26.x<<2)], 4
917[c0060019_04c2c057] ldg.a.u32 r6.y, g[r2.w+(r10.w<<2)], 4
918[c006001d_04c2c0d3] ldg.a.u32 r7.y, g[r2.w+(r26.y<<2)], 4
919[c0060021_04c2c0d5] ldg.a.u32 r8.y, g[r2.w+(r26.z<<2)], 4
920[c0060025_04c2c0d7] ldg.a.u32 r9.y, g[r2.w+(r26.w<<2)], 4
921[00001000_00000000] (ss)nop
922[c0060029_04c2c059] ldg.a.u32 r10.y, g[r2.w+(r11.x<<2)], 4
923[c006002d_04c2c0d9] ldg.a.u32 r11.y, g[r2.w+(r27.x<<2)], 4
924[c0060034_04c2c0db] ldg.a.u32 r13.x, g[r2.w+(r27.y<<2)], 4
925[c0060038_04c2c0dd] ldg.a.u32 r14.x, g[r2.w+(r27.z<<2)], 4
926[66a3803e_003e603f] dp2acc.mixed.low r15.z, r15.w, r17.w, r15.z
927[66a3804a_004a604b] dp2acc.mixed.low r18.z, r18.w, r17.w, r18.z
928[66a3804e_004e604f] dp2acc.mixed.low r19.z, r19.w, r17.w, r19.z
929[66a38042_00426043] dp2acc.mixed.low r16.z, r16.w, r17.w, r16.z
930[66a3803f_403e603f] dp2acc.mixed.high r15.w, r15.w, r17.w, r15.z
931[66a3804b_404a604b] dp2acc.mixed.high r18.w, r18.w, r17.w, r18.z
932[66a3804f_404e604f] dp2acc.mixed.high r19.w, r19.w, r17.w, r19.z
933[66a38043_40426043] dp2acc.mixed.high r16.w, r16.w, r17.w, r16.z
934[66b7803f_003f6054] dp2acc.mixed.low r15.w, r21.x, r27.w, r15.w
935[66b7804b_004b605c] dp2acc.mixed.low r18.w, r23.x, r27.w, r18.w
936[66b7804f_004f6060] dp2acc.mixed.low r19.w, r24.x, r27.w, r19.w
937[66b78043_00436058] dp2acc.mixed.low r16.w, r22.x, r27.w, r16.w
938[66b78054_403f6054] dp2acc.mixed.high r21.x, r21.x, r27.w, r15.w
939[66b7805c_404b605c] dp2acc.mixed.high r23.x, r23.x, r27.w, r18.w
940[66b78060_404f6060] dp2acc.mixed.high r24.x, r24.x, r27.w, r19.w
941[66b78058_40436058] dp2acc.mixed.high r22.x, r22.x, r27.w, r16.w
942[66ba0054_00546055] dp2acc.mixed.low r21.x, r21.y, r29.x, r21.x
943[66ba005c_005c605d] dp2acc.mixed.low r23.x, r23.y, r29.x, r23.x
944[66ba0060_00606061] dp2acc.mixed.low r24.x, r24.y, r29.x, r24.x
945[66ba0058_00586059] dp2acc.mixed.low r22.x, r22.y, r29.x, r22.x
946[66ba0055_40546055] dp2acc.mixed.high r21.y, r21.y, r29.x, r21.x
947[66ba005d_405c605d] dp2acc.mixed.high r23.y, r23.y, r29.x, r23.x
948[66ba0061_40606061] dp2acc.mixed.high r24.y, r24.y, r29.x, r24.x
949[66ba0059_40586059] dp2acc.mixed.high r22.y, r22.y, r29.x, r22.x
950[66ba8055_00556056] dp2acc.mixed.low r21.y, r21.z, r29.y, r21.y
951[66ba805d_005d605e] dp2acc.mixed.low r23.y, r23.z, r29.y, r23.y
952[66ba8061_00616062] dp2acc.mixed.low r24.y, r24.z, r29.y, r24.y
953[66ba8059_0059605a] dp2acc.mixed.low r22.y, r22.z, r29.y, r22.y
954[66ba8056_40556056] dp2acc.mixed.high r21.z, r21.z, r29.y, r21.y
955[66ba805e_405d605e] dp2acc.mixed.high r23.z, r23.z, r29.y, r23.y
956[66ba8062_40616062] dp2acc.mixed.high r24.z, r24.z, r29.y, r24.y
957[66ba805a_4059605a] dp2acc.mixed.high r22.z, r22.z, r29.y, r22.y
958[66a80056_00566057] dp2acc.mixed.low r21.z, r21.w, r20.x, r21.z
959[66a8005e_005e605f] dp2acc.mixed.low r23.z, r23.w, r20.x, r23.z
960[66a80062_00626063] dp2acc.mixed.low r24.z, r24.w, r20.x, r24.z
961[66a8005a_005a605b] dp2acc.mixed.low r22.z, r22.w, r20.x, r22.z
962[66a80057_40566057] dp2acc.mixed.high r21.w, r21.w, r20.x, r21.z
963[66a8005f_405e605f] dp2acc.mixed.high r23.w, r23.w, r20.x, r23.z
964[66a80063_40626063] dp2acc.mixed.high r24.w, r24.w, r20.x, r24.z
965[66a8005b_405a605b] dp2acc.mixed.high r22.w, r22.w, r20.x, r22.z
966[66b80857_0057e076] (nop3) dp2acc.mixed.low r21.w, r29.z, r28.x, r21.w
967[66b80876_4057e076] (nop3) dp2acc.mixed.high r29.z, r29.z, r28.x, r21.w
968[66bd0876_0076e077] (nop3) dp2acc.mixed.low r29.z, r29.w, r30.z, r29.z
969[66bd0877_4076e077] (nop3) dp2acc.mixed.high r29.w, r29.w, r30.z, r29.z
970[66bd8877_0077e078] (nop3) dp2acc.mixed.low r29.w, r30.x, r30.w, r29.w
971[66bd8878_4077e078] (nop3) dp2acc.mixed.high r30.x, r30.x, r30.w, r29.w
972[66a88878_0078e079] (nop3) dp2acc.mixed.low r30.x, r30.y, r20.y, r30.x
973[66a88079_40786079] dp2acc.mixed.high r30.y, r30.y, r20.y, r30.x
974[76b8005f_005f6011] (sy)dp2acc.mixed.low r23.w, r4.y, r28.x, r23.w
975[66b80063_00636015] dp2acc.mixed.low r24.w, r5.y, r28.x, r24.w
976[66b8005b_005b600d] dp2acc.mixed.low r22.w, r3.y, r28.x, r22.w
977[200cc002_00000019] mov.u32u32 r0.z, r6.y
978[66b80011_405f6011] dp2acc.mixed.high r4.y, r4.y, r28.x, r23.w
979[66b80015_40636015] dp2acc.mixed.high r5.y, r5.y, r28.x, r24.w
980[66b8000d_405b600d] dp2acc.mixed.high r3.y, r3.y, r28.x, r22.w
981[66b88079_00796002] dp2acc.mixed.low r30.y, r0.z, r28.y, r30.y
982[66bd0011_00116012] dp2acc.mixed.low r4.y, r4.z, r30.z, r4.y
983[66bd0015_00156016] dp2acc.mixed.low r5.y, r5.z, r30.z, r5.y
984[66bd000d_000d600e] dp2acc.mixed.low r3.y, r3.z, r30.z, r3.y
985[200cc002_00000019] mov.u32u32 r0.z, r6.y
986[66bd0012_40116012] dp2acc.mixed.high r4.z, r4.z, r30.z, r4.y
987[66bd0016_40156016] dp2acc.mixed.high r5.z, r5.z, r30.z, r5.y
988[66bd000e_400d600e] dp2acc.mixed.high r3.z, r3.z, r30.z, r3.y
989[66b88019_40796002] dp2acc.mixed.high r6.y, r0.z, r28.y, r30.y
990[66bd8012_00126013] dp2acc.mixed.low r4.z, r4.w, r30.w, r4.z
991[66bd8016_00166017] dp2acc.mixed.low r5.z, r5.w, r30.w, r5.z
992[66bd800e_000e600f] dp2acc.mixed.low r3.z, r3.w, r30.w, r3.z
993[66be8019_0019601a] dp2acc.mixed.low r6.y, r6.z, r31.y, r6.y
994[66bd8013_40126013] dp2acc.mixed.high r4.w, r4.w, r30.w, r4.z
995[66bd8017_40166017] dp2acc.mixed.high r5.w, r5.w, r30.w, r5.z
996[66bd800f_400e600f] dp2acc.mixed.high r3.w, r3.w, r30.w, r3.z
997[66be801a_4019601a] dp2acc.mixed.high r6.z, r6.z, r31.y, r6.y
998[66a88013_00136014] dp2acc.mixed.low r4.w, r5.x, r20.y, r4.w
999[66a88017_00176018] dp2acc.mixed.low r5.w, r6.x, r20.y, r5.w
1000[66a8800f_000f6010] dp2acc.mixed.low r3.w, r4.x, r20.y, r3.w
1001[66bf001a_001a601b] dp2acc.mixed.low r6.z, r6.w, r31.z, r6.z
1002[66a88014_40136014] dp2acc.mixed.high r5.x, r5.x, r20.y, r4.w
1003[66a88018_40176018] dp2acc.mixed.high r6.x, r6.x, r20.y, r5.w
1004[66a88010_400f6010] dp2acc.mixed.high r4.x, r4.x, r20.y, r3.w
1005[66bf001b_401a601b] dp2acc.mixed.high r6.w, r6.w, r31.z, r6.z
1006[66b88014_00146021] dp2acc.mixed.low r5.x, r8.y, r28.y, r5.x
1007[66b88018_00186025] dp2acc.mixed.low r6.x, r9.y, r28.y, r6.x
1008[66b88010_0010601d] dp2acc.mixed.low r4.x, r7.y, r28.y, r4.x
1009[66a9001b_001b601c] dp2acc.mixed.low r6.w, r7.x, r20.z, r6.w
1010[66b88021_40146021] dp2acc.mixed.high r8.y, r8.y, r28.y, r5.x
1011[66b88025_40186025] dp2acc.mixed.high r9.y, r9.y, r28.y, r6.x
1012[66b8801d_4010601d] dp2acc.mixed.high r7.y, r7.y, r28.y, r4.x
1013[200cc00b_00000038] mov.u32u32 r2.w, r14.x
1014[66be8021_00216022] dp2acc.mixed.low r8.y, r8.z, r31.y, r8.y
1015[66be8025_00256026] dp2acc.mixed.low r9.y, r9.z, r31.y, r9.y
1016[66be801d_001d601e] dp2acc.mixed.low r7.y, r7.z, r31.y, r7.y
1017[200cc00d_00000034] mov.u32u32 r3.y, r13.x
1018[66be8022_40216022] dp2acc.mixed.high r8.z, r8.z, r31.y, r8.y
1019[66be8026_40256026] dp2acc.mixed.high r9.z, r9.z, r31.y, r9.y
1020[66be801e_401d601e] dp2acc.mixed.high r7.z, r7.z, r31.y, r7.y
1021[66a9001c_401b601c] dp2acc.mixed.high r7.x, r7.x, r20.z, r6.w
1022[66bf0022_00226023] dp2acc.mixed.low r8.z, r8.w, r31.z, r8.z
1023[66bf0026_00266027] dp2acc.mixed.low r9.z, r9.w, r31.z, r9.z
1024[66bf001e_001e601f] dp2acc.mixed.low r7.z, r7.w, r31.z, r7.z
1025[66b9001c_001c6029] dp2acc.mixed.low r7.x, r10.y, r28.z, r7.x
1026[66bf0023_40226023] dp2acc.mixed.high r8.w, r8.w, r31.z, r8.z
1027[66bf0027_40266027] dp2acc.mixed.high r9.w, r9.w, r31.z, r9.z
1028[66bf001f_401e601f] dp2acc.mixed.high r7.w, r7.w, r31.z, r7.z
1029[66b90029_401c6029] dp2acc.mixed.high r10.y, r10.y, r28.z, r7.x
1030[66a90023_00236024] dp2acc.mixed.low r8.w, r9.x, r20.z, r8.w
1031[66a90027_00276028] dp2acc.mixed.low r9.w, r10.x, r20.z, r9.w
1032[66a9001f_001f6020] dp2acc.mixed.low r7.w, r8.x, r20.z, r7.w
1033[66bf8029_0029602a] dp2acc.mixed.low r10.y, r10.z, r31.w, r10.y
1034[66a90024_40236024] dp2acc.mixed.high r9.x, r9.x, r20.z, r8.w
1035[66a90028_40276028] dp2acc.mixed.high r10.x, r10.x, r20.z, r9.w
1036[66a90020_401f6020] dp2acc.mixed.high r8.x, r8.x, r20.z, r7.w
1037[66bf802a_4029602a] dp2acc.mixed.high r10.z, r10.z, r31.w, r10.y
1038[66b90024_0024600d] dp2acc.mixed.low r9.x, r3.y, r28.z, r9.x
1039[66b90028_0028600b] dp2acc.mixed.low r10.x, r2.w, r28.z, r10.x
1040[66b90020_0020602d] dp2acc.mixed.low r8.x, r11.y, r28.z, r8.x
1041[200cc00d_00000034] mov.u32u32 r3.y, r13.x
1042[200cc00b_00000038] mov.u32u32 r2.w, r14.x
1043[6680802a_002a602b] dp2acc.mixed.low r10.z, r10.w, r0.y, r10.z
1044[66b9002d_4020602d] dp2acc.mixed.high r11.y, r11.y, r28.z, r8.x
1045[66b90034_4024600d] dp2acc.mixed.high r13.x, r3.y, r28.z, r9.x
1046[66b90038_4028600b] dp2acc.mixed.high r14.x, r2.w, r28.z, r10.x
1047[6680802b_402a602b] dp2acc.mixed.high r10.w, r10.w, r0.y, r10.z
1048[66bf802d_002d602e] dp2acc.mixed.low r11.y, r11.z, r31.w, r11.y
1049[66bf8034_00346035] dp2acc.mixed.low r13.x, r13.y, r31.w, r13.x
1050[66bf8038_00386039] dp2acc.mixed.low r14.x, r14.y, r31.w, r14.x
1051[66a9802b_002b602c] dp2acc.mixed.low r10.w, r11.x, r20.w, r10.w
1052[66bf802e_402d602e] dp2acc.mixed.high r11.z, r11.z, r31.w, r11.y
1053[66bf8035_40346035] dp2acc.mixed.high r13.y, r13.y, r31.w, r13.x
1054[66bf8039_40386039] dp2acc.mixed.high r14.y, r14.y, r31.w, r14.x
1055[66a9802c_402b602c] dp2acc.mixed.high r11.x, r11.x, r20.w, r10.w
1056[6680802e_002e602f] dp2acc.mixed.low r11.z, r11.w, r0.y, r11.z
1057[66808035_00356036] dp2acc.mixed.low r13.y, r13.z, r0.y, r13.y
1058[66808039_0039603a] dp2acc.mixed.low r14.y, r14.z, r0.y, r14.y
1059[4250002c_00d2002c] sub.u r11.x, r11.x, r52.z
1060[6680802f_402e602f] dp2acc.mixed.high r11.w, r11.w, r0.y, r11.z
1061[66808036_40356036] dp2acc.mixed.high r13.z, r13.z, r0.y, r13.y
1062[6680803a_4039603a] dp2acc.mixed.high r14.z, r14.z, r0.y, r14.y
1063[2014402c_0000002c] cov.s32f32 r11.x, r11.x
1064[66a9802f_002f6030] dp2acc.mixed.low r11.w, r12.x, r20.w, r11.w
1065[66a98036_00366037] dp2acc.mixed.low r13.z, r13.w, r20.w, r13.z
1066[66a9803a_003a603b] dp2acc.mixed.low r14.z, r14.w, r20.w, r14.z
1067[63988009_0009002c] mad.f32 r2.y, r11.x, r12.y, r2.y
1068[66a98030_402f6030] dp2acc.mixed.high r12.x, r12.x, r20.w, r11.w
1069[66a98037_40366037] dp2acc.mixed.high r13.w, r13.w, r20.w, r13.z
1070[66a9883b_403a603b] (nop1) dp2acc.mixed.high r14.w, r14.w, r20.w, r14.z
1071[42500030_00d90030] sub.u r12.x, r12.x, r54.y
1072[42500037_00cc0037] sub.u r13.w, r13.w, r51.x
1073[4250083b_00da003b] (nop1) sub.u r14.w, r14.w, r54.z
1074[20144030_00000030] cov.s32f32 r12.x, r12.x
1075[20144037_00000037] cov.s32f32 r13.w, r13.w
1076[2014403b_0000003b] cov.s32f32 r14.w, r14.w
1077[00000000_00000000] nop
1078[63b98008_00080030] mad.f32 r2.x, r12.x, r28.w, r2.x
1079[63be0007_00070037] mad.f32 r1.w, r13.w, r31.x, r1.w
1080[63998006_0006003b] mad.f32 r1.z, r14.w, r12.w, r1.z
1081[01000000_fffffbe1] jump #l26
1082[429000f8_100a0000] l1082:
1082[429000f8_100a0000] cmps.u.lt p0.x, r0.x, c2.z
1083[42984800_100a0000] (nop3) cmps.u.lt hr0.x, r0.x, c2.z
1084[00000100_00000000] (rpt1)nop
1085[06820000_00000000] predt
1086[46f000d8_2010100c] shr.b r54.x, c3.x, 16
1087[465000d9_100c00c1] mull.u r54.y, r48.y, c3.x
1088[465000d8_00d800c1] mull.u r54.x, r48.y, r54.x
1089[46d000d8_201000d8] shl.b r54.x, r54.x, 16
1090[46f000c1_201000c1] shr.b r48.y, r48.y, 16
1091[421000d8_00d900d8] add.u r54.x, r54.x, r54.y
1092[465000c1_00c1100c] mull.u r48.y, c3.x, r48.y
1093[46d000c1_201000c1] shl.b r48.y, r48.y, 16
1094[421000c1_00d800c1] add.u r48.y, r48.y, r54.x
1095[202cc03c_00000006] mov.u32u32 r15.x, c1.z
1096[202cc03d_00000007] mov.u32u32 r15.y, c1.w
1097[4218183e_000500c1] (ss)(nop3) add.u r15.z, r48.y, r1.y
1098[00000200_00000000] (rpt2)nop
1099[c0d6793e_01800012] stg.a.u32 g[r15.x+(r15.z<<2)], r2.y, 1
1100[07820000_00000000] prede
1101[00000600_00000000] (rpt6)nop
1102[42904ac0_100b00c5] (rpt2)cmps.u.lt hr48.x, (r)r49.y, c2.w
1103[438818f8_000000c0] (ss)(nop3) and.b p0.x, hr48.x, hr0.x
1104[00000200_00000000] (rpt2)nop
1105[06820000_00000000] predt
1106[46f000c2_2010100c] shr.b r48.z, c3.x, 16
1107[465000c3_100c00c5] mull.u r48.w, r49.y, c3.x
1108[465000c2_00c200c5] mull.u r48.z, r49.y, r48.z
1109[46d000c2_201000c2] shl.b r48.z, r48.z, 16
1110[46f000c5_201000c5] shr.b r49.y, r49.y, 16
1111[421000c2_00c300c2] add.u r48.z, r48.z, r48.w
1112[465000c5_00c5100c] mull.u r49.y, c3.x, r49.y
1113[46d000c5_201000c5] shl.b r49.y, r49.y, 16
1114[421000c5_00c200c5] add.u r49.y, r49.y, r48.z
1115[202cc03f_00000006] mov.u32u32 r15.w, c1.z
1116[202cc040_00000007] mov.u32u32 r16.x, c1.w
1117[42181841_000500c5] (ss)(nop3) add.u r16.y, r49.y, r1.y
1118[00000200_00000000] (rpt2)nop
1119[c0d67f41_01800010] stg.a.u32 g[r15.w+(r16.y<<2)], r2.x, 1
1120[07820000_00000000] prede
1121[00000600_00000000] (rpt6)nop
1122[438808f8_000000c1] (nop3) and.b p0.x, hr48.y, hr0.x
1123[00000200_00000000] (rpt2)nop
1124[06820000_00000000] predt
1125[46f000c4_2010100c] shr.b r49.x, c3.x, 16
1126[465000c5_100c00c6] mull.u r49.y, r49.z, c3.x
1127[465000c4_00c400c6] mull.u r49.x, r49.z, r49.x
1128[46d000c4_201000c4] shl.b r49.x, r49.x, 16
1129[46f000c6_201000c6] shr.b r49.z, r49.z, 16
1130[421000c4_00c500c4] add.u r49.x, r49.x, r49.y
1131[465000c6_00c6100c] mull.u r49.z, c3.x, r49.z
1132[46d000c6_201000c6] shl.b r49.z, r49.z, 16
1133[421000c6_00c400c6] add.u r49.z, r49.z, r49.x
1134[202cc042_00000006] mov.u32u32 r16.z, c1.z
1135[202cc043_00000007] mov.u32u32 r16.w, c1.w
1136[42181844_000500c6] (ss)(nop3) add.u r17.x, r49.z, r1.y
1137[00000200_00000000] (rpt2)nop
1138[c0d68544_0180000e] stg.a.u32 g[r16.z+(r17.x<<2)], r1.w, 1
1139[07820000_00000000] prede
1140[00000600_00000000] (rpt6)nop
1141[438808f8_000000c2] (nop3) and.b p0.x, hr48.z, hr0.x
1142[00000200_00000000] (rpt2)nop
1143[06820000_00000000] predt
1144[46f000c6_2010100c] shr.b r49.z, c3.x, 16
1145[465000c8_100c00c7] mull.u r50.x, r49.w, c3.x
1146[465000c6_00c600c7] mull.u r49.z, r49.w, r49.z
1147[46d000c6_201000c6] shl.b r49.z, r49.z, 16
1148[46f000c7_201000c7] shr.b r49.w, r49.w, 16
1149[421000c6_00c800c6] add.u r49.z, r49.z, r50.x
1150[465000c7_00c7100c] mull.u r49.w, c3.x, r49.w
1151[46d000c7_201000c7] shl.b r49.w, r49.w, 16
1152[421000c7_00c600c7] add.u r49.w, r49.w, r49.z
1153[202cc045_00000006] mov.u32u32 r17.y, c1.z
1154[202cc046_00000007] mov.u32u32 r17.z, c1.w
1155[42181805_000500c7] (ss)(nop3) add.u r1.y, r49.w, r1.y
1156[00000200_00000000] (rpt2)nop
1157[c0d68b05_0180000c] stg.a.u32 g[r17.y+(r1.y<<2)], r1.z, 1
1158[07820000_00000000] prede
1159[08000600_00000000] l1159:
1159[08000600_00000000] (jp)(rpt6)nop
1160[03000000_00000000] end
1161[00000000_00000000] nop
1162[00000000_00000000] nop
1163[00000000_00000000] nop
1164[00000000_00000000] nop
1165[00000000_00000000] nop
1166[00000000_00000000] nop
1167[00000000_00000000] nop
