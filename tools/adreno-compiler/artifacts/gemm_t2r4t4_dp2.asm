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
  9[46d000c1_200200c1] shl.b r48.y, r48.y, 2
 10[429340ca_100b00c1] cmps.u.ge hr50.z, r48.y, c2.w
 11[20244003_00000008] mov.f32f32 r0.w, c2.x
 12[42101000_000000c0] (ss)add.u r0.x, r48.x, r0.x
 13[42ad00fa_200000ca] (nop2) cmps.s.ne p0.z, hr50.z, h(0)
 14[46d80804_20020000] (nop3) shl.b r1.x, r0.x, 2
 15[429b08f9_100a0004] (nop3) cmps.u.ge p0.y, r1.x, c2.z
 16[00000200_00000000] (rpt2)nop
 17[00c04020_000005c9] brao p0.z, p0.y, #l1498
 18[421000c6_200100c1] add.u r49.z, r48.y, 1
 19[421000c7_200200c1] add.u r49.w, r48.y, 2
 20[421000c8_200300c1] add.u r50.x, r48.y, 3
 21[204cc0cc_00000000] mov.u32u32 r51.x, 0
 22[42d00ac9_101000c6] (rpt2)min.u r50.y, (r)r49.z, c4.x
 23[42100000_00001011] add.u r0.x, c4.y, r0.x
 24[204cc005_00000000] mov.u32u32 r1.y, 0
 25[204cc014_00000000] mov.u32u32 r5.x, 0
 26[204cc013_00000000] mov.u32u32 r4.w, 0
 27[204cc012_00000000] mov.u32u32 r4.z, 0
 28[204cc011_00000000] mov.u32u32 r4.y, 0
 29[204cc010_00000000] mov.u32u32 r4.x, 0
 30[204cc00f_00000000] mov.u32u32 r3.w, 0
 31[204cc00e_00000000] mov.u32u32 r3.z, 0
 32[204cc00d_00000000] mov.u32u32 r3.y, 0
 33[204cc00c_00000000] mov.u32u32 r3.x, 0
 34[204cc00b_00000000] mov.u32u32 r2.w, 0
 35[204cc00a_00000000] mov.u32u32 r2.z, 0
 36[204cc009_00000000] mov.u32u32 r2.y, 0
 37[204cc008_00000000] mov.u32u32 r2.x, 0
 38[204cc007_00000000] mov.u32u32 r1.w, 0
 39[204cc006_00000000] mov.u32u32 r1.z, 0
 40[429340da_100800cc] l40:
 40[429340da_100800cc] cmps.u.ge hr54.z, r51.x, c2.x
 41[42ad18f9_200000da] (ss)(nop3) cmps.s.ne p0.y, hr54.z, h(0)
 42[00000200_00000000] (rpt2)nop
 43[00a00000_0000044d] br p0.y, #l1144
 44[46f000ce_20101008] shr.b r51.z, c2.x, 16
 45[465000cf_100800c1] mull.u r51.w, r48.y, c2.x
 46[46f000d0_201000c1] shr.b r52.x, r48.y, 16
 47[465000ce_00ce00c1] mull.u r51.z, r48.y, r51.z
 48[465000d0_00d01008] mull.u r52.x, c2.x, r52.x
 49[46d000ce_201000ce] shl.b r51.z, r51.z, 16
 50[46d000d0_201000d0] shl.b r52.x, r52.x, 16
 51[421000ce_00cf00ce] add.u r51.z, r51.z, r51.w
 52[421000d0_00ce00d0] add.u r52.x, r52.x, r51.z
 53[421000d0_00cc00d0] add.u r52.x, r52.x, r51.x
 54[46f000d1_201000d0] shr.b r52.y, r52.x, 16
 55[465000d1_00d12049] mull.u r52.y, 73, r52.y
 56[465000d0_204900d0] mull.u r52.x, r52.x, 73
 57[46d000d1_201000d1] shl.b r52.y, r52.y, 16
 58[421000d1_00d000d1] add.u r52.y, r52.y, r52.x
 59[46f002d2_20101008] (rpt2)shr.b r52.z, c2.x, 16
 60[46580ad5_00d200c9] (rpt2)mull.u r53.y, (r)r50.y, (r)r52.z
 61[46d00ad8_201000d5] (rpt2)shl.b r54.x, (r)r53.y, 16
 62[202cc016_00000004] mov.u32u32 r5.z, c1.x
 63[202cc017_00000005] mov.u32u32 r5.w, c1.y
 64[46500015_10080000] mull.u r5.y, r0.x, c2.x
 65[202cc018_00000000] mov.u32u32 r6.x, c0.x
 66[61818015_00150000] madsh.m16 r5.y, r0.x, r0.w, r5.y
 67[202cc019_00000001] mov.u32u32 r6.y, c0.y
 68[4210101b_204100d1] (ss)add.u r6.w, r52.y, 65
 69[4210001c_204500d1] add.u r7.x, r52.y, 69
 70[200cc01d_000000d1] mov.u32u32 r7.y, r52.y
 71[421000d1_200100d1] add.u r52.y, r52.y, 1
 72[61800015_00151008] madsh.m16 r5.y, c2.x, r0.x, r5.y
 73[204cc054_00000000] mov.u32u32 r21.x, 0
 74[204cc063_00000000] mov.u32u32 r24.w, 0
 75[204cc062_00000000] mov.u32u32 r24.z, 0
 76[c006001e_04c58037] ldg.a.u32 r7.z, g[r5.z+(r6.w<<2)], 4
 77[42100015_00cc0015] add.u r5.y, r5.y, r51.x
 78[c0060022_04c58039] ldg.a.u32 r8.z, g[r5.z+(r7.x<<2)], 4
 79[204cc061_00000000] mov.u32u32 r24.y, 0
 80[c0060026_01c5803b] ldg.a.u32 r9.z, g[r5.z+(r7.y<<2)], 1
 81[204cc060_00000000] mov.u32u32 r24.x, 0
 82[204cc05f_00000000] mov.u32u32 r23.w, 0
 83[204cc05e_00000000] mov.u32u32 r23.z, 0
 84[204cc05d_00000000] mov.u32u32 r23.y, 0
 85[204cc05c_00000000] mov.u32u32 r23.x, 0
 86[204cc05b_00000000] mov.u32u32 r22.w, 0
 87[204cc05a_00000000] mov.u32u32 r22.z, 0
 88[204cc059_00000000] mov.u32u32 r22.y, 0
 89[204cc058_00000000] mov.u32u32 r22.x, 0
 90[204cc057_00000000] mov.u32u32 r21.w, 0
 91[204cc056_00000000] mov.u32u32 r21.z, 0
 92[204cc055_00000000] mov.u32u32 r21.y, 0
 93[46d0001a_20020015] shl.b r6.z, r5.y, 2
 94[300cc0db_0000001e] (sy)mov.u32u32 r54.w, r7.z
 95[200cc0dc_0000001f] mov.u32u32 r55.x, r7.w
 96[200cc0dd_00000020] mov.u32u32 r55.y, r8.x
 97[200cc0de_00000021] mov.u32u32 r55.z, r8.y
 98[200cc0c2_00000022] mov.u32u32 r48.z, r8.z
 99[200cc0c3_00000023] mov.u32u32 r48.w, r8.w
100[200cc0c4_00000024] mov.u32u32 r49.x, r9.x
101[200cc0c5_00000025] mov.u32u32 r49.y, r9.y
102[46d010cd_201000db] (ss)shl.b r51.y, r54.w, 16
103[471000d2_201000db] ashr.b r52.z, r54.w, 16
104[46d000ce_201000dc] shl.b r51.z, r55.x, 16
105[471000d3_201000dc] ashr.b r52.w, r55.x, 16
106[46d000cf_201000dd] shl.b r51.w, r55.y, 16
107[471000d4_201000dd] ashr.b r53.x, r55.y, 16
108[46d000d0_201000de] shl.b r52.x, r55.z, 16
109[471000d5_201000de] ashr.b r53.y, r55.z, 16
110[471000cd_201000cd] ashr.b r51.y, r51.y, 16
111[471000db_201000c2] ashr.b r54.w, r48.z, 16
112[471000ce_201000ce] ashr.b r51.z, r51.z, 16
113[471000dc_201000c3] ashr.b r55.x, r48.w, 16
114[471000cf_201000cf] ashr.b r51.w, r51.w, 16
115[471000dd_201000c4] ashr.b r55.y, r49.x, 16
116[471000d0_201000d0] ashr.b r52.x, r52.x, 16
117[421000cd_00d200cd] add.u r51.y, r51.y, r52.z
118[421000cd_00ce00cd] add.u r51.y, r51.y, r51.z
119[46d000d2_201000c2] shl.b r52.z, r48.z, 16
120[421000cd_00d300cd] add.u r51.y, r51.y, r52.w
121[46f000ce_201000c9] shr.b r51.z, r50.y, 16
122[471000d2_201000d2] ashr.b r52.z, r52.z, 16
123[421000cd_00cf00cd] add.u r51.y, r51.y, r51.w
124[46d000d3_201000c3] shl.b r52.w, r48.w, 16
125[421000cd_00d400cd] add.u r51.y, r51.y, r53.x
126[471000d3_201000d3] ashr.b r52.w, r52.w, 16
127[421000cd_00d000cd] add.u r51.y, r51.y, r52.x
128[46d000d4_201000c4] shl.b r53.x, r49.x, 16
129[421000cd_00d500cd] add.u r51.y, r51.y, r53.y
130[471000d4_201000d4] ashr.b r53.x, r53.x, 16
131[421000cd_00d200cd] add.u r51.y, r51.y, r52.z
132[46d000d5_201000c5] shl.b r53.y, r49.y, 16
133[421000cd_00db00cd] add.u r51.y, r51.y, r54.w
134[465000d2_00ce1008] mull.u r52.z, c2.x, r51.z
135[471000d5_201000d5] ashr.b r53.y, r53.y, 16
136[421000cd_00d300cd] add.u r51.y, r51.y, r52.w
137[465000db_100800c9] mull.u r54.w, r50.y, c2.x
138[421000cd_00dc00cd] add.u r51.y, r51.y, r55.x
139[421000c2_00db00d8] add.u r48.z, r54.x, r54.w
140[421000cd_00d400cd] add.u r51.y, r51.y, r53.x
141[421000cd_00dd00cd] add.u r51.y, r51.y, r55.y
142[421000cd_00d500cd] add.u r51.y, r51.y, r53.y
143[46d000d5_201000d2] shl.b r53.y, r52.z, 16
144[421000d8_00c200d5] add.u r54.x, r53.y, r48.z
145[421000db_00cc00d8] add.u r54.w, r54.x, r51.x
146[46f000c2_201000db] shr.b r48.z, r54.w, 16
147[465000ce_204900db] mull.u r51.z, r54.w, 73
148[465000d2_00c22049] mull.u r52.z, 73, r48.z
149[46d000d5_201000d2] shl.b r53.y, r52.z, 16
150[421000d8_00ce00d5] add.u r54.x, r53.y, r51.z
151[46f009cf_201000ca] (rpt1)shr.b r51.w, (r)r50.z, 16
152[465009dc_100800ca] (rpt1)mull.u r55.x, (r)r50.z, c2.x
153[465801d3_00cf1008] (rpt1)mull.u r52.w, c2.x, (r)r51.w
154[421809c3_00dc00d9] (rpt1)add.u r48.w, (r)r54.y, (r)r55.x
155[46d009d6_201000d3] (rpt1)shl.b r53.z, (r)r52.w, 16
156[421809d9_00c300d6] (rpt1)add.u r54.y, (r)r53.z, (r)r48.w
157[421009dc_00cc00d9] (rpt1)add.u r55.x, (r)r54.y, r51.x
158[46f000c3_201000dc] shr.b r48.w, r55.x, 16
159[465000cf_204900dc] mull.u r51.w, r55.x, 73
160[46f000c4_201000dd] shr.b r49.x, r55.y, 16
161[465000d0_204900dd] mull.u r52.x, r55.y, 73
162[465801d3_00c32049] (rpt1)mull.u r52.w, 73, (r)r48.w
163[46d009d6_201000d3] (rpt1)shl.b r53.z, (r)r52.w, 16
164[421809d9_00cf00d6] (rpt1)add.u r54.y, (r)r53.z, (r)r51.w
165[471000de_201000c5] ashr.b r55.z, r49.y, 16
166[421009db_200100d8] (rpt1)add.u r54.w, (r)r54.x, 1
167[421000cd_00de00cd] add.u r51.y, r51.y, r55.z
168[42101027_204100d8] (ss)add.u r9.w, r54.x, 65
169[42100028_204500d8] add.u r10.x, r54.x, 69
170[200cc029_000000d8] mov.u32u32 r10.y, r54.x
171[4210002a_204100d9] add.u r10.z, r54.y, 65
172[4210002b_204500d9] add.u r10.w, r54.y, 69
173[200cc02c_000000d9] mov.u32u32 r11.x, r54.y
174[42100031_204100da] add.u r12.y, r54.z, 65
175[c006002d_04c5804f] ldg.a.u32 r11.y, g[r5.z+(r9.w<<2)], 4
176[42100032_204500da] add.u r12.z, r54.z, 69
177[c0060034_04c58051] ldg.a.u32 r13.x, g[r5.z+(r10.x<<2)], 4
178[200cc033_000000da] mov.u32u32 r12.w, r54.z
179[c0060038_01c58053] ldg.a.u32 r14.x, g[r5.z+(r10.y<<2)], 1
180[00000000_00000000] nop
181[c0060039_04c58055] ldg.a.u32 r14.y, g[r5.z+(r10.z<<2)], 4
182[00000000_00000000] nop
183[c006003d_04c58057] ldg.a.u32 r15.y, g[r5.z+(r10.w<<2)], 4
184[00000000_00000000] nop
185[c0060041_01c58059] ldg.a.u32 r16.y, g[r5.z+(r11.x<<2)], 1
186[00000000_00000000] nop
187[c0060042_04c58063] ldg.a.u32 r16.z, g[r5.z+(r12.y<<2)], 4
188[00000000_00000000] nop
189[c0060046_04c58065] ldg.a.u32 r17.z, g[r5.z+(r12.z<<2)], 4
190[00000000_00000000] nop
191[c006004a_01c58067] ldg.a.u32 r18.z, g[r5.z+(r12.w<<2)], 1
192[c006004e_04c6202b] ldg.a.u32 r19.z, g[r6.x+(r5.y<<4)], 4
193[300cc0c2_0000002d] (sy)mov.u32u32 r48.z, r11.y
194[200cc0c3_0000002e] mov.u32u32 r48.w, r11.z
195[200cc0cf_00000043] mov.u32u32 r51.w, r16.w
196[200cc0c4_0000002f] mov.u32u32 r49.x, r11.w
197[200cc0c5_00000030] mov.u32u32 r49.y, r12.x
198[200cc0d2_00000034] mov.u32u32 r52.z, r13.x
199[200cc0d3_00000035] mov.u32u32 r52.w, r13.y
200[200cc0d4_00000036] mov.u32u32 r53.x, r13.z
201[200cc0d5_00000037] mov.u32u32 r53.y, r13.w
202[200cc0d6_00000039] mov.u32u32 r53.z, r14.y
203[200cc0d7_0000003a] mov.u32u32 r53.w, r14.z
204[200cc0d8_0000003b] mov.u32u32 r54.x, r14.w
205[200cc0d9_0000003c] mov.u32u32 r54.y, r15.x
206[200cc0dd_0000003d] mov.u32u32 r55.y, r15.y
207[200cc0de_0000003e] mov.u32u32 r55.z, r15.z
208[200cc0df_0000003f] mov.u32u32 r55.w, r15.w
209[200cc0c0_00000040] mov.u32u32 r48.x, r16.x
210[200cc0ce_00000042] mov.u32u32 r51.z, r16.z
211[200cc0d0_00000044] mov.u32u32 r52.x, r17.x
212[46d01001_201000c2] (ss)shl.b r0.y, r48.z, 16
213[471000c2_201000c2] ashr.b r48.z, r48.z, 16
214[200cc04b_000000cf] mov.u32u32 r18.w, r51.w
215[200cc0cf_00000045] mov.u32u32 r51.w, r17.y
216[00000000_00000000] nop
217[47180801_20100001] (nop3) ashr.b r0.y, r0.y, 16
218[42101001_00c20001] (ss)add.u r0.y, r0.y, r48.z
219[46d000c2_201000c3] shl.b r48.z, r48.w, 16
220[471000c2_201000c2] ashr.b r48.z, r48.z, 16
221[471000c3_201000c3] ashr.b r48.w, r48.w, 16
222[200cc04c_000000cf] mov.u32u32 r19.x, r51.w
223[200cc0cf_00000046] mov.u32u32 r51.w, r17.z
224[00000000_00000000] nop
225[42101001_00c20001] (ss)add.u r0.y, r0.y, r48.z
226[200cc04d_000000cf] mov.u32u32 r19.y, r51.w
227[200cc0cf_00000047] mov.u32u32 r51.w, r17.w
228[00000000_00000000] nop
229[200cc0c2_00000001] mov.u32u32 r48.z, r0.y
230[421010c2_00c300c2] (ss)add.u r48.z, r48.z, r48.w
231[46d000c3_201000c4] shl.b r48.w, r49.x, 16
232[471000c3_201000c3] ashr.b r48.w, r48.w, 16
233[471000c4_201000c4] ashr.b r49.x, r49.x, 16
234[421000c2_00c300c2] add.u r48.z, r48.z, r48.w
235[421000c2_00c400c2] add.u r48.z, r48.z, r49.x
236[46d000c3_201000d2] shl.b r48.w, r52.z, 16
237[46d000c4_201000c5] shl.b r49.x, r49.y, 16
238[471000c3_201000c3] ashr.b r48.w, r48.w, 16
239[471000d2_201000d2] ashr.b r52.z, r52.z, 16
240[471000c4_201000c4] ashr.b r49.x, r49.x, 16
241[471000c5_201000c5] ashr.b r49.y, r49.y, 16
242[421000c2_00c400c2] add.u r48.z, r48.z, r49.x
243[421000c2_00c500c2] add.u r48.z, r48.z, r49.y
244[46d000c4_201000d3] shl.b r49.x, r52.w, 16
245[421000c2_00c300c2] add.u r48.z, r48.z, r48.w
246[46d000c5_201000d4] shl.b r49.y, r53.x, 16
247[471000c4_201000c4] ashr.b r49.x, r49.x, 16
248[471000d3_201000d3] ashr.b r52.w, r52.w, 16
249[421000c2_00d200c2] add.u r48.z, r48.z, r52.z
250[471000c5_201000c5] ashr.b r49.y, r49.y, 16
251[471000d4_201000d4] ashr.b r53.x, r53.x, 16
252[421000c2_00c400c2] add.u r48.z, r48.z, r49.x
253[46d000d2_201000d6] shl.b r52.z, r53.z, 16
254[421000c2_00d300c2] add.u r48.z, r48.z, r52.w
255[46d000c4_201000d5] shl.b r49.x, r53.y, 16
256[471000d2_201000d2] ashr.b r52.z, r52.z, 16
257[421000c2_00c500c2] add.u r48.z, r48.z, r49.y
258[471000d3_201000d6] ashr.b r52.w, r53.z, 16
259[471000c4_201000c4] ashr.b r49.x, r49.x, 16
260[471000d5_201000d5] ashr.b r53.y, r53.y, 16
261[421000c2_00d400c2] add.u r48.z, r48.z, r53.x
262[421000d2_00d300d2] add.u r52.z, r52.z, r52.w
263[471000d6_201000d9] ashr.b r53.z, r54.y, 16
264[421000c2_00c400c2] add.u r48.z, r48.z, r49.x
265[471000d4_201000d7] ashr.b r53.x, r53.w, 16
266[46d000d3_201000d7] shl.b r52.w, r53.w, 16
267[421000c2_00d500c2] add.u r48.z, r48.z, r53.y
268[471000d3_201000d3] ashr.b r52.w, r52.w, 16
269[471000d5_201000d8] ashr.b r53.y, r54.x, 16
270[421000d2_00d300d2] add.u r52.z, r52.z, r52.w
271[421000d2_00d400d2] add.u r52.z, r52.z, r53.x
272[46d000d3_201000dd] shl.b r52.w, r55.y, 16
273[46d000d4_201000d8] shl.b r53.x, r54.x, 16
274[471000d4_201000d4] ashr.b r53.x, r53.x, 16
275[421000d2_00d400d2] add.u r52.z, r52.z, r53.x
276[421000d2_00d500d2] add.u r52.z, r52.z, r53.y
277[471000d4_201000dd] ashr.b r53.x, r55.y, 16
278[46d000d5_201000d9] shl.b r53.y, r54.y, 16
279[471000d5_201000d5] ashr.b r53.y, r53.y, 16
280[421000d2_00d500d2] add.u r52.z, r52.z, r53.y
281[421000d2_00d600d2] add.u r52.z, r52.z, r53.z
282[471000d5_201000d3] ashr.b r53.y, r52.w, 16
283[421000d2_00d500d2] add.u r52.z, r52.z, r53.y
284[46d000d3_201000ce] shl.b r52.w, r51.z, 16
285[421000d2_00d400d2] add.u r52.z, r52.z, r53.x
286[471000d5_201000de] ashr.b r53.y, r55.z, 16
287[46d000d4_201000de] shl.b r53.x, r55.z, 16
288[471000d6_201000d4] ashr.b r53.z, r53.x, 16
289[421000d2_00d600d2] add.u r52.z, r52.z, r53.z
290[471000d4_201000ce] ashr.b r53.x, r51.z, 16
291[421000d2_00d500d2] add.u r52.z, r52.z, r53.y
292[471000d6_201000df] ashr.b r53.z, r55.w, 16
293[46d000d5_201000df] shl.b r53.y, r55.w, 16
294[471000d7_201000d5] ashr.b r53.w, r53.y, 16
295[421000d2_00d700d2] add.u r52.z, r52.z, r53.w
296[471000d5_201000d3] ashr.b r53.y, r52.w, 16
297[421000d2_00d600d2] add.u r52.z, r52.z, r53.z
298[471000d7_201000c0] ashr.b r53.w, r48.x, 16
299[421000d5_00d400d5] add.u r53.y, r53.y, r53.x
300[46d000d6_201000c0] shl.b r53.z, r48.x, 16
301[471000d8_201000d6] ashr.b r54.x, r53.z, 16
302[421000d2_00d800d2] add.u r52.z, r52.z, r54.x
303[421000d2_00d700d2] add.u r52.z, r52.z, r53.w
304[46d000d8_201000d0] shl.b r54.x, r52.x, 16
305[471000d0_201000d0] ashr.b r52.x, r52.x, 16
306[200cc052_000000cf] mov.u32u32 r20.z, r51.w
307[200cc0cf_00000048] mov.u32u32 r51.w, r18.x
308[200cd0dd_0000004c] (ss)mov.u32u32 r55.y, r19.x
309[200cc0d9_0000004b] mov.u32u32 r54.y, r18.w
310[200cc0de_0000004d] mov.u32u32 r55.z, r19.y
311[200cc0ce_00000052] mov.u32u32 r51.z, r20.z
312[200cc053_000000cf] mov.u32u32 r20.w, r51.w
313[200cc0cf_00000049] mov.u32u32 r51.w, r18.y
314[46d010d4_201000d9] (ss)shl.b r53.x, r54.y, 16
315[471000d7_201000d9] ashr.b r53.w, r54.y, 16
316[471000d6_201000d4] ashr.b r53.z, r53.x, 16
317[46d000d9_201000dd] shl.b r54.y, r55.y, 16
318[421000d5_00d600d5] add.u r53.y, r53.y, r53.z
319[471000dd_201000dd] ashr.b r55.y, r55.y, 16
320[421000d5_00d700d5] add.u r53.y, r53.y, r53.w
321[471000d7_201000d8] ashr.b r53.w, r54.x, 16
322[421000d5_00d700d5] add.u r53.y, r53.y, r53.w
323[471000d8_201000d9] ashr.b r54.x, r54.y, 16
324[421000d5_00d000d5] add.u r53.y, r53.y, r52.x
325[421000d5_00d800d5] add.u r53.y, r53.y, r54.x
326[421000d5_00dd00d5] add.u r53.y, r53.y, r55.y
327[46d000d6_201000de] shl.b r53.z, r55.z, 16
328[46d000d7_201000ce] shl.b r53.w, r51.z, 16
329[46d000d9_201000cf] shl.b r54.y, r51.w, 16
330[471000d6_201000d6] ashr.b r53.z, r53.z, 16
331[471000de_201000de] ashr.b r55.z, r55.z, 16
332[471000d7_201000d7] ashr.b r53.w, r53.w, 16
333[471000ce_201000ce] ashr.b r51.z, r51.z, 16
334[471000d9_201000d9] ashr.b r54.y, r54.y, 16
335[421000d5_00d600d5] add.u r53.y, r53.y, r53.z
336[421000d5_00de00d5] add.u r53.y, r53.y, r55.z
337[421000d5_00d700d5] add.u r53.y, r53.y, r53.w
338[471000de_201000cf] ashr.b r55.z, r51.w, 16
339[421800d5_00ce00d5] (nop2) add.u r53.y, r53.y, r51.z
340[200cd0dd_00000053] (ss)mov.u32u32 r55.y, r20.w
341[46d010d8_201000dd] (ss)shl.b r54.x, r55.y, 16
342[471000d8_201000d8] ashr.b r54.x, r54.x, 16
343[471000dd_201000dd] ashr.b r55.y, r55.y, 16
344[421000d5_00d800d5] add.u r53.y, r53.y, r54.x
345[421000d5_00dd00d5] add.u r53.y, r53.y, r55.y
346[421000d5_00d900d5] add.u r53.y, r53.y, r54.y
347[421000d5_00de00d5] add.u r53.y, r53.y, r55.z
348[204cc0de_00000000] mov.u32u32 r55.z, 0
349[46d000c0_200400de] l349:
349[46d000c0_200400de] shl.b r48.x, r55.z, 4
350[421000c3_00c000d1] add.u r48.w, r52.y, r48.x
351[421009c4_00c000db] (rpt1)add.u r49.x, (r)r54.w, r48.x
352[421000df_200100da] add.u r55.w, r54.z, 1
353[421000ce_00c000df] add.u r51.z, r55.w, r48.x
354[421000d6_200400c0] add.u r53.z, r48.x, 4
355[421000cf_00d600dc] add.u r51.w, r55.x, r53.z
356[421000d7_200800c0] add.u r53.w, r48.x, 8
357[421000d0_00d700db] add.u r52.x, r54.w, r53.w
358[421000d3_00d700dc] add.u r52.w, r55.x, r53.w
359[421000d8_200c00c0] add.u r54.x, r48.x, 12
360[202cc064_00000002] mov.u32u32 r25.x, c0.z
361[202cc065_00000003] mov.u32u32 r25.y, c0.w
362[202cc066_00000004] mov.u32u32 r25.z, c1.x
363[202cc067_00000005] mov.u32u32 r25.w, c1.y
364[204cc068_03030303] mov.u32u32 r26.x, 0x3030303
365[42101069_00de001a] (ss)add.u r26.y, r6.z, r55.z
366[421000de_200100de] add.u r55.z, r55.z, 1
367[200cc071_000000c3] mov.u32u32 r28.y, r48.w
368[421000c3_00d600d1] add.u r48.w, r52.y, r53.z
369[200cc072_000000c4] mov.u32u32 r28.z, r49.x
370[421000c4_00d700d1] add.u r49.x, r52.y, r53.w
371[421000d7_00d700df] add.u r53.w, r55.w, r53.w
372[200cc073_000000c5] mov.u32u32 r28.w, r49.y
373[421000c5_00d800d1] add.u r49.y, r52.y, r54.x
374[46d00069_20040069] shl.b r26.y, r26.y, 4
375[200cc074_000000ce] mov.u32u32 r29.x, r51.z
376[421000ce_00d600db] add.u r51.z, r54.w, r53.z
377[421000d6_00d600df] add.u r53.z, r55.w, r53.z
378[421000df_00d800df] add.u r55.w, r55.w, r54.x
379[200cc077_000000cf] mov.u32u32 r29.w, r51.w
380[200cc07a_000000d0] mov.u32u32 r30.z, r52.x
381[4210006a_20040069] add.u r26.z, r26.y, 4
382[4210006b_20080069] add.u r26.w, r26.y, 8
383[4210006c_200c0069] add.u r27.x, r26.y, 12
384[c006006d_04d900d3] ldg.a.u32 r27.y, g[r25.x+(r26.y<<2)], 4
385[200cd075_000000c3] (ss)mov.u32u32 r29.y, r48.w
386[421000c3_00d800db] add.u r48.w, r54.w, r54.x
387[200cc076_000000ce] mov.u32u32 r29.z, r51.z
388[200cc078_000000d6] mov.u32u32 r30.x, r53.z
389[200cc079_000000c4] mov.u32u32 r30.y, r49.x
390[c0060015_04d900d5] ldg.a.u32 r5.y, g[r25.x+(r26.z<<2)], 4
391[421000c4_00d800dc] add.u r49.x, r55.x, r54.x
392[200cc07b_000000d3] mov.u32u32 r30.w, r52.w
393[c006001b_04d900d7] ldg.a.u32 r6.w, g[r25.x+(r26.w<<2)], 4
394[200cc07c_000000d7] mov.u32u32 r31.x, r53.w
395[c006001f_04d900d9] ldg.a.u32 r7.w, g[r25.x+(r27.x<<2)], 4
396[c0060027_04d980e3] ldg.a.u32 r9.w, g[r25.z+(r28.y<<2)], 4
397[c006002b_04d980e5] ldg.a.u32 r10.w, g[r25.z+(r28.z<<2)], 4
398[c006002f_04d980e7] ldg.a.u32 r11.w, g[r25.z+(r28.w<<2)], 4
399[c0060033_04d980e9] ldg.a.u32 r12.w, g[r25.z+(r29.x<<2)], 4
400[200cc07d_000000c5] mov.u32u32 r31.y, r49.y
401[200cd07e_000000c3] (ss)mov.u32u32 r31.z, r48.w
402[200cc07f_000000c4] mov.u32u32 r31.w, r49.x
403[200cc001_000000df] mov.u32u32 r0.y, r55.w
404[429300f9_200400de] cmps.u.ge p0.y, r55.z, 4
405[53900039_1020006d] (sy)and.b r14.y, r27.y, c8.x
406[200cc002_00000027] mov.u32u32 r0.z, r9.w
407[43900042_10200015] and.b r16.z, r5.y, c8.x
408[43900069_1020001b] and.b r26.y, r6.w, c8.x
409[640a8446_00683002] shrm r17.z, 2, r5.y, r26.x
410[669c8063_00636002] dp2acc.mixed.low r24.w, r0.z, r14.y, r24.w
411[200cc002_0000002b] mov.u32u32 r0.z, r10.w
412[66a10062_00626027] dp2acc.mixed.low r24.z, r9.w, r16.z, r24.z
413[200cc019_00000028] mov.u32u32 r6.y, r10.x
414[66a1005e_005e602b] dp2acc.mixed.low r23.z, r10.w, r16.z, r23.z
415[669c805f_005f6002] dp2acc.mixed.low r23.w, r0.z, r14.y, r23.w
416[200cc002_0000002f] mov.u32u32 r0.z, r11.w
417[66a10062_40626027] dp2acc.mixed.high r24.z, r9.w, r16.z, r24.z
418[66a1005a_005a602f] dp2acc.mixed.low r22.z, r11.w, r16.z, r22.z
419[66a1005e_405e602b] dp2acc.mixed.high r23.z, r10.w, r16.z, r23.z
420[669c805b_005b6002] dp2acc.mixed.low r22.w, r0.z, r14.y, r22.w
421[200cc002_00000033] mov.u32u32 r0.z, r12.w
422[66a30062_00626019] dp2acc.mixed.low r24.z, r6.y, r17.z, r24.z
423[200cc019_0000002c] mov.u32u32 r6.y, r11.x
424[6436843d_00683002] shrm r15.y, 2, r27.y, r26.x
425[669c8057_00576002] dp2acc.mixed.low r21.w, r0.z, r14.y, r21.w
426[200cc002_00000027] mov.u32u32 r0.z, r9.w
427[66a10056_00566033] dp2acc.mixed.low r21.z, r12.w, r16.z, r21.z
428[66a1005a_405a602f] dp2acc.mixed.high r22.z, r11.w, r16.z, r22.z
429[66a3005e_005e6019] dp2acc.mixed.low r23.z, r6.y, r17.z, r23.z
430[669c8063_40636002] dp2acc.mixed.high r24.w, r0.z, r14.y, r24.w
431[200cc002_0000002b] mov.u32u32 r0.z, r10.w
432[200cc019_00000030] mov.u32u32 r6.y, r12.x
433[66a10042_40566033] dp2acc.mixed.high r16.z, r12.w, r16.z, r21.z
434[669e8063_00636028] dp2acc.mixed.low r24.w, r10.x, r15.y, r24.w
435[669c805f_405f6002] dp2acc.mixed.high r23.w, r0.z, r14.y, r23.w
436[200cc002_0000002f] mov.u32u32 r0.z, r11.w
437[66a3005a_005a6019] dp2acc.mixed.low r22.z, r6.y, r17.z, r22.z
438[200cc019_00000034] mov.u32u32 r6.y, r13.x
439[669e805f_005f602c] dp2acc.mixed.low r23.w, r11.x, r15.y, r23.w
440[669c805b_405b6002] dp2acc.mixed.high r22.w, r0.z, r14.y, r22.w
441[200cc002_00000033] mov.u32u32 r0.z, r12.w
442[6436843e_00683004] shrm r15.z, 4, r27.y, r26.x
443[669e8063_40636028] dp2acc.mixed.high r24.w, r10.x, r15.y, r24.w
444[669e805b_005b6030] dp2acc.mixed.low r22.w, r12.x, r15.y, r22.w
445[669c8039_40576002] dp2acc.mixed.high r14.y, r0.z, r14.y, r21.w
446[200cc002_00000027] mov.u32u32 r0.z, r9.w
447[66a30042_00426019] dp2acc.mixed.low r16.z, r6.y, r17.z, r16.z
448[669e805f_405f602c] dp2acc.mixed.high r23.w, r11.x, r15.y, r23.w
449[669e8039_00396034] dp2acc.mixed.low r14.y, r13.x, r15.y, r14.y
450[66b48061_00616002] dp2acc.mixed.low r24.y, r0.z, r26.y, r24.y
451[200cc002_0000002b] mov.u32u32 r0.z, r10.w
452[669e805b_405b6030] dp2acc.mixed.high r22.w, r12.x, r15.y, r22.w
453[200cc019_00000028] mov.u32u32 r6.y, r10.x
454[669e803d_40396034] dp2acc.mixed.high r15.y, r13.x, r15.y, r14.y
455[66b4805d_005d6002] dp2acc.mixed.low r23.y, r0.z, r26.y, r23.y
456[200cc002_0000002f] mov.u32u32 r0.z, r11.w
457[43900039_1020001f] and.b r14.y, r7.w, c8.x
458[669f0063_00636029] dp2acc.mixed.low r24.w, r10.y, r15.z, r24.w
459[669f005f_005f602d] dp2acc.mixed.low r23.w, r11.y, r15.z, r23.w
460[66b48059_00596002] dp2acc.mixed.low r22.y, r0.z, r26.y, r22.y
461[200cc002_00000033] mov.u32u32 r0.z, r12.w
462[669f005b_005b6031] dp2acc.mixed.low r22.w, r12.y, r15.z, r22.w
463[66a30062_40626019] dp2acc.mixed.high r24.z, r6.y, r17.z, r24.z
464[669f003d_003d6035] dp2acc.mixed.low r15.y, r13.y, r15.z, r15.y
465[66b48055_00556002] dp2acc.mixed.low r21.y, r0.z, r26.y, r21.y
466[200cc002_00000027] mov.u32u32 r0.z, r9.w
467[669c8060_00606027] dp2acc.mixed.low r24.x, r9.w, r14.y, r24.x
468[669c805c_005c602b] dp2acc.mixed.low r23.x, r10.w, r14.y, r23.x
469[669c8058_0058602f] dp2acc.mixed.low r22.x, r11.w, r14.y, r22.x
470[66b48061_40616002] dp2acc.mixed.high r24.y, r0.z, r26.y, r24.y
471[200cc002_0000002b] mov.u32u32 r0.z, r10.w
472[669c8054_00546033] dp2acc.mixed.low r21.x, r12.w, r14.y, r21.x
473[200cc019_0000002c] mov.u32u32 r6.y, r11.x
474[640d8471_00683002] shrm r28.y, 2, r6.w, r26.x
475[66b4805d_405d6002] dp2acc.mixed.high r23.y, r0.z, r26.y, r23.y
476[200cc002_0000002f] mov.u32u32 r0.z, r11.w
477[6436846d_00683006] shrm r27.y, 6, r27.y, r26.x
478[669f0063_40636029] dp2acc.mixed.high r24.w, r10.y, r15.z, r24.w
479[669f005f_405f602d] dp2acc.mixed.high r23.w, r11.y, r15.z, r23.w
480[66b48059_40596002] dp2acc.mixed.high r22.y, r0.z, r26.y, r22.y
481[200cc002_00000033] mov.u32u32 r0.z, r12.w
482[669f005b_405b6031] dp2acc.mixed.high r22.w, r12.y, r15.z, r22.w
483[669c8027_40606027] dp2acc.mixed.high r9.w, r9.w, r14.y, r24.x
484[669c802b_405c602b] dp2acc.mixed.high r10.w, r10.w, r14.y, r23.x
485[66a3005e_405e6019] dp2acc.mixed.high r23.z, r6.y, r17.z, r23.z
486[669c802f_4058602f] dp2acc.mixed.high r11.w, r11.w, r14.y, r22.x
487[66b48069_40556002] dp2acc.mixed.high r26.y, r0.z, r26.y, r21.y
488[669c8033_40546033] dp2acc.mixed.high r12.w, r12.w, r14.y, r21.x
489[669f003e_403d6035] dp2acc.mixed.high r15.z, r13.y, r15.z, r15.y
490[200cc019_00000030] mov.u32u32 r6.y, r12.x
491[640f843d_00683002] shrm r15.y, 2, r7.w, r26.x
492[66b88061_00616028] dp2acc.mixed.low r24.y, r10.x, r28.y, r24.y
493[66b8805d_005d602c] dp2acc.mixed.low r23.y, r11.x, r28.y, r23.y
494[66b68063_0063602a] dp2acc.mixed.low r24.w, r10.z, r27.y, r24.w
495[66b6805f_005f602e] dp2acc.mixed.low r23.w, r11.z, r27.y, r23.w
496[66b88059_00596030] dp2acc.mixed.low r22.y, r12.x, r28.y, r22.y
497[66b6805b_005b6032] dp2acc.mixed.low r22.w, r12.z, r27.y, r22.w
498[66b88069_00696034] dp2acc.mixed.low r26.y, r13.x, r28.y, r26.y
499[66b6803e_003e6036] dp2acc.mixed.low r15.z, r13.z, r27.y, r15.z
500[66a3005a_405a6019] dp2acc.mixed.high r22.z, r6.y, r17.z, r22.z
501[669e8027_00276028] dp2acc.mixed.low r9.w, r10.x, r15.y, r9.w
502[669e802b_002b602c] dp2acc.mixed.low r10.w, r11.x, r15.y, r10.w
503[669e802f_002f6030] dp2acc.mixed.low r11.w, r12.x, r15.y, r11.w
504[669e8033_00336034] dp2acc.mixed.low r12.w, r13.x, r15.y, r12.w
505[200cc019_00000034] mov.u32u32 r6.y, r13.x
506[640a8447_00683004] shrm r17.w, 4, r5.y, r26.x
507[640d8472_00683004] shrm r28.z, 4, r6.w, r26.x
508[66b88061_40616028] dp2acc.mixed.high r24.y, r10.x, r28.y, r24.y
509[66b8805d_405d602c] dp2acc.mixed.high r23.y, r11.x, r28.y, r23.y
510[66b68063_4063602a] dp2acc.mixed.high r24.w, r10.z, r27.y, r24.w
511[66b6805f_405f602e] dp2acc.mixed.high r23.w, r11.z, r27.y, r23.w
512[66b88059_40596030] dp2acc.mixed.high r22.y, r12.x, r28.y, r22.y
513[66b6805b_405b6032] dp2acc.mixed.high r22.w, r12.z, r27.y, r22.w
514[66a30046_40426019] dp2acc.mixed.high r17.z, r6.y, r17.z, r16.z
515[c0060042_04d980eb] ldg.a.u32 r16.z, g[r25.z+(r29.y<<2)], 4
516[669e8028_40276028] dp2acc.mixed.high r10.x, r10.x, r15.y, r9.w
517[669e802c_402b602c] dp2acc.mixed.high r11.x, r11.x, r15.y, r10.w
518[669e8030_402f6030] dp2acc.mixed.high r12.x, r12.x, r15.y, r11.w
519[66b88071_40696034] dp2acc.mixed.high r28.y, r13.x, r28.y, r26.y
520[66b6806d_403e6036] dp2acc.mixed.high r27.y, r13.z, r27.y, r15.z
521[669e8034_40336034] dp2acc.mixed.high r13.x, r13.x, r15.y, r12.w
522[640f843e_00683004] shrm r15.z, 4, r7.w, r26.x
523[66a38062_00626029] dp2acc.mixed.low r24.z, r10.y, r17.w, r24.z
524[66a3805e_005e602d] dp2acc.mixed.low r23.z, r11.y, r17.w, r23.z
525[66a3805a_005a6031] dp2acc.mixed.low r22.z, r12.y, r17.w, r22.z
526[66b90061_00616029] dp2acc.mixed.low r24.y, r10.y, r28.z, r24.y
527[66b9005d_005d602d] dp2acc.mixed.low r23.y, r11.y, r28.z, r23.y
528[66b90059_00596031] dp2acc.mixed.low r22.y, r12.y, r28.z, r22.y
529[66a38046_00466035] dp2acc.mixed.low r17.z, r13.y, r17.w, r17.z
530[66b90071_00716035] dp2acc.mixed.low r28.y, r13.y, r28.z, r28.y
531[669f0028_00286029] dp2acc.mixed.low r10.x, r10.y, r15.z, r10.x
532[669f002c_002c602d] dp2acc.mixed.low r11.x, r11.y, r15.z, r11.x
533[669f0030_00306031] dp2acc.mixed.low r12.x, r12.y, r15.z, r12.x
534[669f0034_00346035] dp2acc.mixed.low r13.x, r13.y, r15.z, r13.x
535[66a38062_40626029] dp2acc.mixed.high r24.z, r10.y, r17.w, r24.z
536[66a3805e_405e602d] dp2acc.mixed.high r23.z, r11.y, r17.w, r23.z
537[66a3805a_405a6031] dp2acc.mixed.high r22.z, r12.y, r17.w, r22.z
538[66b90061_40616029] dp2acc.mixed.high r24.y, r10.y, r28.z, r24.y
539[66b9005d_405d602d] dp2acc.mixed.high r23.y, r11.y, r28.z, r23.y
540[66b90059_40596031] dp2acc.mixed.high r22.y, r12.y, r28.z, r22.y
541[66a38047_40466035] dp2acc.mixed.high r17.w, r13.y, r17.w, r17.z
542[669f0029_40286029] dp2acc.mixed.high r10.y, r10.y, r15.z, r10.x
543[669f002d_402c602d] dp2acc.mixed.high r11.y, r11.y, r15.z, r11.x
544[669f0031_40306031] dp2acc.mixed.high r12.y, r12.y, r15.z, r12.x
545[66b90072_40716035] dp2acc.mixed.high r28.z, r13.y, r28.z, r28.y
546[669f0035_40346035] dp2acc.mixed.high r13.y, r13.y, r15.z, r13.x
547[c006003d_04d980ed] ldg.a.u32 r15.y, g[r25.z+(r29.z<<2)], 4
548[640a8415_00683006] shrm r5.y, 6, r5.y, r26.x
549[640d841b_00683006] shrm r6.w, 6, r6.w, r26.x
550[640f841f_00683006] shrm r7.w, 6, r7.w, r26.x
551[4390003a_1020006e] and.b r14.z, r27.z, c8.x
552[668a8062_0062602a] dp2acc.mixed.low r24.z, r10.z, r5.y, r24.z
553[668a805e_005e602e] dp2acc.mixed.low r23.z, r11.z, r5.y, r23.z
554[668a805a_005a6032] dp2acc.mixed.low r22.z, r12.z, r5.y, r22.z
555[668a8047_00476036] dp2acc.mixed.low r17.w, r13.z, r5.y, r17.w
556[668d8061_0061602a] dp2acc.mixed.low r24.y, r10.z, r6.w, r24.y
557[668d805d_005d602e] dp2acc.mixed.low r23.y, r11.z, r6.w, r23.y
558[668d8059_00596032] dp2acc.mixed.low r22.y, r12.z, r6.w, r22.y
559[668d8072_00726036] dp2acc.mixed.low r28.z, r13.z, r6.w, r28.z
560[668f8029_0029602a] dp2acc.mixed.low r10.y, r10.z, r7.w, r10.y
561[668f802d_002d602e] dp2acc.mixed.low r11.y, r11.z, r7.w, r11.y
562[668f8035_00356036] dp2acc.mixed.low r13.y, r13.z, r7.w, r13.y
563[43900053_10200016] and.b r20.w, r5.z, c8.x
564[4390006a_1020001c] and.b r26.z, r7.x, c8.x
565[668a8062_4062602a] dp2acc.mixed.high r24.z, r10.z, r5.y, r24.z
566[668a805e_405e602e] dp2acc.mixed.high r23.z, r11.z, r5.y, r23.z
567[668a805a_405a6032] dp2acc.mixed.high r22.z, r12.z, r5.y, r22.z
568[668d8061_4061602a] dp2acc.mixed.high r24.y, r10.z, r6.w, r24.y
569[668d805d_405d602e] dp2acc.mixed.high r23.y, r11.z, r6.w, r23.y
570[668d8059_40596032] dp2acc.mixed.high r22.y, r12.z, r6.w, r22.y
571[668a8015_40476036] dp2acc.mixed.high r5.y, r13.z, r5.y, r17.w
572[668f802a_4029602a] dp2acc.mixed.high r10.z, r10.z, r7.w, r10.y
573[668f802e_402d602e] dp2acc.mixed.high r11.z, r11.z, r7.w, r11.y
574[668d801b_40726036] dp2acc.mixed.high r6.w, r13.z, r6.w, r28.z
575[668f8036_40356036] dp2acc.mixed.high r13.z, r13.z, r7.w, r13.y
576[43900072_10200020] and.b r28.z, r8.x, c8.x
577[640b0456_00683002] shrm r21.z, 2, r5.z, r26.x
578[640e0458_00683002] shrm r22.x, 2, r7.x, r26.x
579[64101475_00683002] (ss)shrm r29.y, 2, r8.x, r26.x
580[64370446_00683002] shrm r17.z, 2, r27.z, r26.x
581[640b0457_00683004] shrm r21.w, 4, r5.z, r26.x
582[640e045c_00683004] shrm r23.x, 4, r7.x, r26.x
583[64100402_00683004] shrm r0.z, 4, r8.x, r26.x
584[64370447_00683004] shrm r17.w, 4, r27.z, r26.x
585[640e041c_00683006] shrm r7.x, 6, r7.x, r26.x
586[64100420_00683006] shrm r8.x, 6, r8.x, r26.x
587[6437046e_00683006] shrm r27.z, 6, r27.z, r26.x
588[4390003c_10200070] and.b r15.x, r28.x, c8.x
589[640b0416_00683006] shrm r5.z, 6, r5.z, r26.x
590[668f8031_00316032] dp2acc.mixed.low r12.y, r12.z, r7.w, r12.y
591[4390003b_1020006f] and.b r14.w, r27.w, c8.x
592[4390006b_1020001d] and.b r26.w, r7.y, c8.x
593[43900073_10200021] and.b r28.w, r8.y, c8.x
594[668f8032_40316032] dp2acc.mixed.high r12.z, r12.z, r7.w, r12.y
595[43900054_10200017] and.b r21.x, r5.w, c8.x
596[64378419_00683002] shrm r6.y, 2, r27.w, r26.x
597[640e8425_00683002] shrm r9.y, 2, r7.y, r26.x
598[6437841f_00683004] shrm r7.w, 4, r27.w, r26.x
599[640e8427_00683004] shrm r9.w, 4, r7.y, r26.x
600[6437846f_00683006] shrm r27.w, 6, r27.w, r26.x
601[640e841d_00683006] shrm r7.y, 6, r7.y, r26.x
602[640b8423_00683002] shrm r8.w, 2, r5.w, r26.x
603[640b8424_00683004] shrm r9.x, 4, r5.w, r26.x
604[4390006c_1020001e] and.b r27.x, r7.z, c8.x
605[43900074_10200022] and.b r29.x, r8.z, c8.x
606[43900055_10200018] and.b r21.y, r6.x, c8.x
607[6438042b_00683002] shrm r10.w, 2, r28.x, r26.x
608[640c042f_00683004] shrm r11.w, 4, r6.x, r26.x
609[64110433_00683002] shrm r12.w, 2, r8.z, r26.x
610[64108428_00683002] shrm r10.x, 2, r8.y, r26.x
611[6438042c_00683004] shrm r11.x, 4, r28.x, r26.x
612[640f0430_00683002] shrm r12.x, 2, r7.z, r26.x
613[64110434_00683004] shrm r13.x, 4, r8.z, r26.x
614[64108429_00683004] shrm r10.y, 4, r8.y, r26.x
615[640c042d_00683002] shrm r11.y, 2, r6.x, r26.x
616[640f0431_00683004] shrm r12.y, 4, r7.z, r26.x
617[640b8417_00683006] shrm r5.w, 6, r5.w, r26.x
618[64380470_00683006] shrm r28.x, 6, r28.x, r26.x
619[64110422_00683006] shrm r8.z, 6, r8.z, r26.x
620[64108421_00683006] shrm r8.y, 6, r8.y, r26.x
621[640c0418_00683006] shrm r6.x, 6, r6.x, r26.x
622[640f041e_00683006] shrm r7.z, 6, r7.z, r26.x
623[300cc035_00000042] (sy)mov.u32u32 r13.y, r16.z
624[669d0063_00636042] dp2acc.mixed.low r24.w, r16.z, r14.z, r24.w
625[669d005f_005f603d] dp2acc.mixed.low r23.w, r15.y, r14.z, r23.w
626[66a98062_00626042] dp2acc.mixed.low r24.z, r16.z, r20.w, r24.z
627[66a9805e_005e603d] dp2acc.mixed.low r23.z, r15.y, r20.w, r23.z
628[66b50061_00616042] dp2acc.mixed.low r24.y, r16.z, r26.z, r24.y
629[66b5005d_005d603d] dp2acc.mixed.low r23.y, r15.y, r26.z, r23.y
630[66b9002e_002e603d] dp2acc.mixed.low r11.z, r15.y, r28.z, r11.z
631[66b9002a_002a6035] dp2acc.mixed.low r10.z, r13.y, r28.z, r10.z
632[200cc035_00000042] mov.u32u32 r13.y, r16.z
633[669d0063_40636042] dp2acc.mixed.high r24.w, r16.z, r14.z, r24.w
634[669d005f_405f603d] dp2acc.mixed.high r23.w, r15.y, r14.z, r23.w
635[66a98062_40626042] dp2acc.mixed.high r24.z, r16.z, r20.w, r24.z
636[66a9805e_405e603d] dp2acc.mixed.high r23.z, r15.y, r20.w, r23.z
637[66b50061_40616042] dp2acc.mixed.high r24.y, r16.z, r26.z, r24.y
638[66b5005d_405d603d] dp2acc.mixed.high r23.y, r15.y, r26.z, r23.y
639[66b90042_402a6035] dp2acc.mixed.high r16.z, r13.y, r28.z, r10.z
640[66b9003d_402e603d] dp2acc.mixed.high r15.y, r15.y, r28.z, r11.z
641[200cc035_0000003e] mov.u32u32 r13.y, r15.z
642[66a3005f_005f603e] dp2acc.mixed.low r23.w, r15.z, r17.z, r23.w
643[66ac005d_005d603e] dp2acc.mixed.low r23.y, r15.z, r22.x, r23.y
644[66ba803d_003d603e] dp2acc.mixed.low r15.y, r15.z, r29.y, r15.y
645[66ab005e_005e6035] dp2acc.mixed.low r23.z, r13.y, r21.z, r23.z
646[200cc035_0000003e] mov.u32u32 r13.y, r15.z
647[200cc02a_0000003f] mov.u32u32 r10.z, r15.w
648[66a3005f_405f603e] dp2acc.mixed.high r23.w, r15.z, r17.z, r23.w
649[66ac005d_405d603e] dp2acc.mixed.high r23.y, r15.z, r22.x, r23.y
650[66ab005e_405e6035] dp2acc.mixed.high r23.z, r13.y, r21.z, r23.z
651[66ba803e_403d603e] dp2acc.mixed.high r15.z, r15.z, r29.y, r15.y
652[66a3805f_005f602a] dp2acc.mixed.low r23.w, r10.z, r17.w, r23.w
653[66ae005d_005d603f] dp2acc.mixed.low r23.y, r15.w, r23.x, r23.y
654[66ab805e_005e603f] dp2acc.mixed.low r23.z, r15.w, r21.w, r23.z
655[6681003e_003e603f] dp2acc.mixed.low r15.z, r15.w, r0.z, r15.z
656[200cc02a_0000003f] mov.u32u32 r10.z, r15.w
657[66ae005d_405d603f] dp2acc.mixed.high r23.y, r15.w, r23.x, r23.y
658[66ab805e_405e603f] dp2acc.mixed.high r23.z, r15.w, r21.w, r23.z
659[6681003f_403e603f] dp2acc.mixed.high r15.w, r15.w, r0.z, r15.z
660[66a3805f_405f602a] dp2acc.mixed.high r23.w, r10.z, r17.w, r23.w
661[200cc035_00000040] mov.u32u32 r13.y, r16.x
662[668e005d_005d6040] dp2acc.mixed.low r23.y, r16.x, r7.x, r23.y
663[6690003f_003f6040] dp2acc.mixed.low r15.w, r16.x, r8.x, r15.w
664[66b7005f_005f6040] dp2acc.mixed.low r23.w, r16.x, r27.z, r23.w
665[200cc02a_0000003c] mov.u32u32 r10.z, r15.x
666[668b005e_005e6035] dp2acc.mixed.low r23.z, r13.y, r5.z, r23.z
667[668e005d_405d6040] dp2acc.mixed.high r23.y, r16.x, r7.x, r23.y
668[66b7005f_405f6040] dp2acc.mixed.high r23.w, r16.x, r27.z, r23.w
669[200cc035_00000040] mov.u32u32 r13.y, r16.x
670[66900040_403f6040] dp2acc.mixed.high r16.x, r16.x, r8.x, r15.w
671[c006003c_04d980ef] ldg.a.u32 r15.x, g[r25.z+(r29.w<<2)], 4
672[200cc02e_0000003b] mov.u32u32 r11.z, r14.w
673[66a30063_00636043] dp2acc.mixed.low r24.w, r16.w, r17.z, r24.w
674[668b005e_405e6035] dp2acc.mixed.high r23.z, r13.y, r5.z, r23.z
675[66ab0062_00626043] dp2acc.mixed.low r24.z, r16.w, r21.z, r24.z
676[66ac0061_00616043] dp2acc.mixed.low r24.y, r16.w, r22.x, r24.y
677[66a30063_40636043] dp2acc.mixed.high r24.w, r16.w, r17.z, r24.w
678[66ba8042_00426043] dp2acc.mixed.low r16.z, r16.w, r29.y, r16.z
679[66ab0062_40626043] dp2acc.mixed.high r24.z, r16.w, r21.z, r24.z
680[66ac0061_40616043] dp2acc.mixed.high r24.y, r16.w, r22.x, r24.y
681[66a38063_00636044] dp2acc.mixed.low r24.w, r17.x, r17.w, r24.w
682[66ba8043_40426043] dp2acc.mixed.high r16.w, r16.w, r29.y, r16.z
683[66ab8062_00626044] dp2acc.mixed.low r24.z, r17.x, r21.w, r24.z
684[66ae0061_00616044] dp2acc.mixed.low r24.y, r17.x, r23.x, r24.y
685[66a38063_40636044] dp2acc.mixed.high r24.w, r17.x, r17.w, r24.w
686[66810043_00436044] dp2acc.mixed.low r16.w, r17.x, r0.z, r16.w
687[66ab8062_40626044] dp2acc.mixed.high r24.z, r17.x, r21.w, r24.z
688[66ae0061_40616044] dp2acc.mixed.high r24.y, r17.x, r23.x, r24.y
689[66b70063_00636045] dp2acc.mixed.low r24.w, r17.y, r27.z, r24.w
690[66810044_40436044] dp2acc.mixed.high r17.x, r17.x, r0.z, r16.w
691[668b0062_00626045] dp2acc.mixed.low r24.z, r17.y, r5.z, r24.z
692[668e0061_00616045] dp2acc.mixed.low r24.y, r17.y, r7.x, r24.y
693[66b70063_40636045] dp2acc.mixed.high r24.w, r17.y, r27.z, r24.w
694[66900044_00446045] dp2acc.mixed.low r17.x, r17.y, r8.x, r17.x
695[668b0062_40626045] dp2acc.mixed.high r24.z, r17.y, r5.z, r24.z
696[668e0861_40616045] (nop1) dp2acc.mixed.high r24.y, r17.y, r7.x, r24.y
697[66900045_40446045] dp2acc.mixed.high r17.y, r17.y, r8.x, r17.x
698[300cc035_0000003c] (sy)mov.u32u32 r13.y, r15.x
699[669d005b_005b603c] dp2acc.mixed.low r22.w, r15.x, r14.z, r22.w
700[66a9805a_005a603c] dp2acc.mixed.low r22.z, r15.x, r20.w, r22.z
701[66b50059_0059603c] dp2acc.mixed.low r22.y, r15.x, r26.z, r22.y
702[66b90032_00326035] dp2acc.mixed.low r12.z, r13.y, r28.z, r12.z
703[200cc035_0000003c] mov.u32u32 r13.y, r15.x
704[669d005b_405b603c] dp2acc.mixed.high r22.w, r15.x, r14.z, r22.w
705[66a9805a_405a603c] dp2acc.mixed.high r22.z, r15.x, r20.w, r22.z
706[66b50059_4059603c] dp2acc.mixed.high r22.y, r15.x, r26.z, r22.y
707[66b9003c_40326035] dp2acc.mixed.high r15.x, r13.y, r28.z, r12.z
708[66a3005b_005b603d] dp2acc.mixed.low r22.w, r15.y, r17.z, r22.w
709[66ab005a_005a603d] dp2acc.mixed.low r22.z, r15.y, r21.z, r22.z
710[66ac0059_0059603d] dp2acc.mixed.low r22.y, r15.y, r22.x, r22.y
711[66ba803c_003c603d] dp2acc.mixed.low r15.x, r15.y, r29.y, r15.x
712[66a3005b_405b603d] dp2acc.mixed.high r22.w, r15.y, r17.z, r22.w
713[66ab005a_405a603d] dp2acc.mixed.high r22.z, r15.y, r21.z, r22.z
714[66ac0059_4059603d] dp2acc.mixed.high r22.y, r15.y, r22.x, r22.y
715[66ba803d_403c603d] dp2acc.mixed.high r15.y, r15.y, r29.y, r15.x
716[66a3805b_005b603e] dp2acc.mixed.low r22.w, r15.z, r17.w, r22.w
717[66ab805a_005a603e] dp2acc.mixed.low r22.z, r15.z, r21.w, r22.z
718[66ae0059_0059603e] dp2acc.mixed.low r22.y, r15.z, r23.x, r22.y
719[6681003d_003d603e] dp2acc.mixed.low r15.y, r15.z, r0.z, r15.y
720[66a3805b_405b603e] dp2acc.mixed.high r22.w, r15.z, r17.w, r22.w
721[66ab805a_405a603e] dp2acc.mixed.high r22.z, r15.z, r21.w, r22.z
722[66ae0059_4059603e] dp2acc.mixed.high r22.y, r15.z, r23.x, r22.y
723[6681003e_403d603e] dp2acc.mixed.high r15.z, r15.z, r0.z, r15.y
724[66b7005b_005b603f] dp2acc.mixed.low r22.w, r15.w, r27.z, r22.w
725[668b005a_005a603f] dp2acc.mixed.low r22.z, r15.w, r5.z, r22.z
726[668e0059_0059603f] dp2acc.mixed.low r22.y, r15.w, r7.x, r22.y
727[6690003e_003e603f] dp2acc.mixed.low r15.z, r15.w, r8.x, r15.z
728[66b7005b_405b603f] dp2acc.mixed.high r22.w, r15.w, r27.z, r22.w
729[668b005a_405a603f] dp2acc.mixed.high r22.z, r15.w, r5.z, r22.z
730[668e0059_4059603f] dp2acc.mixed.high r22.y, r15.w, r7.x, r22.y
731[6690003f_403e603f] dp2acc.mixed.high r15.w, r15.w, r8.x, r15.z
732[c006003b_04d980f1] ldg.a.u32 r14.w, g[r25.z+(r30.x<<2)], 4
733[300cc032_0000003b] (sy)mov.u32u32 r12.z, r14.w
734[669d006d_006d603b] dp2acc.mixed.low r27.y, r14.w, r14.z, r27.y
735[66b5001b_001b603b] dp2acc.mixed.low r6.w, r14.w, r26.z, r6.w
736[66b90036_0036603b] dp2acc.mixed.low r13.z, r14.w, r28.z, r13.z
737[66a98015_00156032] dp2acc.mixed.low r5.y, r12.z, r20.w, r5.y
738[200cc032_0000003b] mov.u32u32 r12.z, r14.w
739[669d003a_406d603b] dp2acc.mixed.high r14.z, r14.w, r14.z, r27.y
740[66b5006a_401b603b] dp2acc.mixed.high r26.z, r14.w, r26.z, r6.w
741[66b9003b_4036603b] dp2acc.mixed.high r14.w, r14.w, r28.z, r13.z
742[66a98053_40156032] dp2acc.mixed.high r20.w, r12.z, r20.w, r5.y
743[200cc015_0000003c] mov.u32u32 r5.y, r15.x
744[00000000_00000000] nop
745[66ba803b_003b603c] dp2acc.mixed.low r14.w, r15.x, r29.y, r14.w
746[66ab0053_0053603c] dp2acc.mixed.low r20.w, r15.x, r21.z, r20.w
747[66a3003a_003a6015] dp2acc.mixed.low r14.z, r5.y, r17.z, r14.z
748[200cc015_0000003c] mov.u32u32 r5.y, r15.x
749[00000000_00000000] nop
750[66ab0856_4053603c] (nop1) dp2acc.mixed.high r21.z, r15.x, r21.z, r20.w
751[66a30046_403a6015] dp2acc.mixed.high r17.z, r5.y, r17.z, r14.z
752[200cc015_0000003c] mov.u32u32 r5.y, r15.x
753[66ab8856_0056603d] (nop1) dp2acc.mixed.low r21.z, r15.y, r21.w, r21.z
754[66a38046_0046603d] dp2acc.mixed.low r17.z, r15.y, r17.w, r17.z
755[66ac006a_006a6015] dp2acc.mixed.low r26.z, r5.y, r22.x, r26.z
756[200cc015_0000003c] mov.u32u32 r5.y, r15.x
757[66ba803c_403b603c] dp2acc.mixed.high r15.x, r15.x, r29.y, r14.w
758[66a38047_4046603d] dp2acc.mixed.high r17.w, r15.y, r17.w, r17.z
759[66ab8057_4056603d] dp2acc.mixed.high r21.w, r15.y, r21.w, r21.z
760[66ac0058_406a6015] dp2acc.mixed.high r22.x, r5.y, r22.x, r26.z
761[6681003c_003c603d] dp2acc.mixed.low r15.x, r15.y, r0.z, r15.x
762[66b70047_0047603e] dp2acc.mixed.low r17.w, r15.z, r27.z, r17.w
763[200cc015_0000003e] mov.u32u32 r5.y, r15.z
764[66ae0058_0058603d] dp2acc.mixed.low r22.x, r15.y, r23.x, r22.x
765[668b0057_0057603e] dp2acc.mixed.low r21.w, r15.z, r5.z, r21.w
766[66b7006e_4047603e] dp2acc.mixed.high r27.z, r15.z, r27.z, r17.w
767[c0060046_04d980f3] ldg.a.u32 r17.z, g[r25.z+(r30.y<<2)], 4
768[c0060075_04d980f5] ldg.a.u32 r29.y, g[r25.z+(r30.z<<2)], 4
769[00000000_00000000] nop
770[66ae005c_4058603d] dp2acc.mixed.high r23.x, r15.y, r23.x, r22.x
771[6681003d_403c603d] dp2acc.mixed.high r15.y, r15.y, r0.z, r15.x
772[c0060039_04d980f7] ldg.a.u32 r14.y, g[r25.z+(r30.w<<2)], 4
773[668b0816_4057603e] (nop1) dp2acc.mixed.high r5.z, r15.z, r5.z, r21.w
774[668e005c_005c6015] dp2acc.mixed.low r23.x, r5.y, r7.x, r23.x
775[200cc015_0000003e] mov.u32u32 r5.y, r15.z
776[6690003d_003de03e] (nop2) dp2acc.mixed.low r15.y, r15.z, r8.x, r15.y
777[668e001c_405c6015] dp2acc.mixed.high r7.x, r5.y, r7.x, r23.x
778[6690003e_403d603e] dp2acc.mixed.high r15.z, r15.z, r8.x, r15.y
779[76970063_00636046] (sy)dp2acc.mixed.low r24.w, r17.z, r11.z, r24.w
780[66b58061_00616046] dp2acc.mixed.low r24.y, r17.z, r26.w, r24.y
781[66b98045_00456046] dp2acc.mixed.low r17.y, r17.z, r28.w, r17.y
782[200cc015_00000046] mov.u32u32 r5.y, r17.z
783[66970063_40636046] dp2acc.mixed.high r24.w, r17.z, r11.z, r24.w
784[66b58061_40616046] dp2acc.mixed.high r24.y, r17.z, r26.w, r24.y
785[200cc002_00000047] mov.u32u32 r0.z, r17.w
786[66aa0062_00626015] dp2acc.mixed.low r24.z, r5.y, r21.x, r24.z
787[200cc015_00000046] mov.u32u32 r5.y, r17.z
788[66b98046_40456046] dp2acc.mixed.high r17.z, r17.z, r28.w, r17.y
789[c0060042_04d980f9] ldg.a.u32 r16.z, g[r25.z+(r31.x<<2)], 4
790[668c8063_00636002] dp2acc.mixed.low r24.w, r0.z, r6.y, r24.w
791[200cc002_00000047] mov.u32u32 r0.z, r17.w
792[6697005f_005f6075] dp2acc.mixed.low r23.w, r29.y, r11.z, r23.w
793[6697005b_005b6039] dp2acc.mixed.low r22.w, r14.y, r11.z, r22.w
794[66aa005a_005a6039] dp2acc.mixed.low r22.z, r14.y, r21.x, r22.z
795[66928061_00616002] dp2acc.mixed.low r24.y, r0.z, r9.y, r24.y
796[200cc002_00000047] mov.u32u32 r0.z, r17.w
797[6697005f_405f6075] dp2acc.mixed.high r23.w, r29.y, r11.z, r23.w
798[6697005b_405b6039] dp2acc.mixed.high r22.w, r14.y, r11.z, r22.w
799[66aa005a_405a6039] dp2acc.mixed.high r22.z, r14.y, r21.x, r22.z
800[668c8063_40636002] dp2acc.mixed.high r24.w, r0.z, r6.y, r24.w
801[200cc002_00000047] mov.u32u32 r0.z, r17.w
802[668c805f_005f6076] dp2acc.mixed.low r23.w, r29.z, r6.y, r23.w
803[668c805b_005b603a] dp2acc.mixed.low r22.w, r14.z, r6.y, r22.w
804[668f8063_00636048] dp2acc.mixed.low r24.w, r18.x, r7.w, r24.w
805[66928061_40616002] dp2acc.mixed.high r24.y, r0.z, r9.y, r24.y
806[200cc002_00000049] mov.u32u32 r0.z, r18.y
807[668c805f_405f6076] dp2acc.mixed.high r23.w, r29.z, r6.y, r23.w
808[668f8063_40636048] dp2acc.mixed.high r24.w, r18.x, r7.w, r24.w
809[66938061_00616048] dp2acc.mixed.low r24.y, r18.x, r9.w, r24.y
810[668c805b_405b603a] dp2acc.mixed.high r22.w, r14.z, r6.y, r22.w
811[66aa0062_40626015] dp2acc.mixed.high r24.z, r5.y, r21.x, r24.z
812[66b78063_00636002] dp2acc.mixed.low r24.w, r0.z, r27.w, r24.w
813[66938061_40616048] dp2acc.mixed.high r24.y, r18.x, r9.w, r24.y
814[200cc002_00000049] mov.u32u32 r0.z, r18.y
815[66918062_00626047] dp2acc.mixed.low r24.z, r17.w, r8.w, r24.z
816[200cc015_00000048] mov.u32u32 r5.y, r18.x
817[66940046_00466047] dp2acc.mixed.low r17.z, r17.w, r10.x, r17.z
818[668e8061_00616002] dp2acc.mixed.low r24.y, r0.z, r7.y, r24.y
819[200cc002_00000049] mov.u32u32 r0.z, r18.y
820[66918062_40626047] dp2acc.mixed.high r24.z, r17.w, r8.w, r24.z
821[66940047_40466047] dp2acc.mixed.high r17.w, r17.w, r10.x, r17.z
822[66aa005e_005e6075] dp2acc.mixed.low r23.z, r29.y, r21.x, r23.z
823[66b78063_40636002] dp2acc.mixed.high r24.w, r0.z, r27.w, r24.w
824[200cc002_00000049] mov.u32u32 r0.z, r18.y
825[66920062_00626015] dp2acc.mixed.low r24.z, r5.y, r9.x, r24.z
826[200cc015_00000048] mov.u32u32 r5.y, r18.x
827[66b98040_00406075] dp2acc.mixed.low r16.x, r29.y, r28.w, r16.x
828[668e8061_40616002] dp2acc.mixed.high r24.y, r0.z, r7.y, r24.y
829[200cc002_00000075] mov.u32u32 r0.z, r29.y
830[66920062_40626015] dp2acc.mixed.high r24.z, r5.y, r9.x, r24.z
831[66948047_00476048] dp2acc.mixed.low r17.w, r18.x, r10.y, r17.w
832[66aa005e_405e6075] dp2acc.mixed.high r23.z, r29.y, r21.x, r23.z
833[66b5805d_005d6002] dp2acc.mixed.low r23.y, r0.z, r26.w, r23.y
834[200cc002_00000075] mov.u32u32 r0.z, r29.y
835[66948048_40476048] dp2acc.mixed.high r18.x, r18.x, r10.y, r17.w
836[66b98075_40406075] dp2acc.mixed.high r29.y, r29.y, r28.w, r16.x
837[668b8062_00626049] dp2acc.mixed.low r24.z, r18.y, r5.w, r24.z
838[66b5805d_405d6002] dp2acc.mixed.high r23.y, r0.z, r26.w, r23.y
839[200cc002_00000077] mov.u32u32 r0.z, r29.w
840[66908048_00486049] dp2acc.mixed.low r18.x, r18.y, r8.y, r18.x
841[668b8062_40626049] dp2acc.mixed.high r24.z, r18.y, r5.w, r24.z
842[6692805d_005d6076] dp2acc.mixed.low r23.y, r29.z, r9.y, r23.y
843[668f805f_005f6002] dp2acc.mixed.low r23.w, r0.z, r7.w, r23.w
844[200cc002_00000077] mov.u32u32 r0.z, r29.w
845[66908049_40486049] dp2acc.mixed.high r18.y, r18.y, r8.y, r18.x
846[6692805d_405d6076] dp2acc.mixed.high r23.y, r29.z, r9.y, r23.y
847[6691805e_005e6076] dp2acc.mixed.low r23.z, r29.z, r8.w, r23.z
848[6691805a_005a603a] dp2acc.mixed.low r22.z, r14.z, r8.w, r22.z
849[66940075_00756076] dp2acc.mixed.low r29.y, r29.z, r10.x, r29.y
850[6693805d_005d6002] dp2acc.mixed.low r23.y, r0.z, r9.w, r23.y
851[200cc002_00000077] mov.u32u32 r0.z, r29.w
852[6691805e_405e6076] dp2acc.mixed.high r23.z, r29.z, r8.w, r23.z
853[6691805a_405a603a] dp2acc.mixed.high r22.z, r14.z, r8.w, r22.z
854[66940076_40756076] dp2acc.mixed.high r29.z, r29.z, r10.x, r29.y
855[668f805f_405f6002] dp2acc.mixed.high r23.w, r0.z, r7.w, r23.w
856[200cc002_00000077] mov.u32u32 r0.z, r29.w
857[6692005e_005e6077] dp2acc.mixed.low r23.z, r29.w, r9.x, r23.z
858[6692005a_005a603b] dp2acc.mixed.low r22.z, r14.w, r9.x, r22.z
859[66b7805f_005f6078] dp2acc.mixed.low r23.w, r30.x, r27.w, r23.w
860[6693805d_405d6002] dp2acc.mixed.high r23.y, r0.z, r9.w, r23.y
861[200cc002_00000039] mov.u32u32 r0.z, r14.y
862[6692005e_405e6077] dp2acc.mixed.high r23.z, r29.w, r9.x, r23.z
863[66b7805f_405f6078] dp2acc.mixed.high r23.w, r30.x, r27.w, r23.w
864[668e805d_005d6078] dp2acc.mixed.low r23.y, r30.x, r7.y, r23.y
865[66b58059_00596002] dp2acc.mixed.low r22.y, r0.z, r26.w, r22.y
866[200cc002_00000039] mov.u32u32 r0.z, r14.y
867[66948076_00766077] dp2acc.mixed.low r29.z, r29.w, r10.y, r29.z
868[668e805d_405d6078] dp2acc.mixed.high r23.y, r30.x, r7.y, r23.y
869[668b805e_005e6078] dp2acc.mixed.low r23.z, r30.x, r5.w, r23.z
870[66b9803f_003f6002] dp2acc.mixed.low r15.w, r0.z, r28.w, r15.w
871[200cc002_00000039] mov.u32u32 r0.z, r14.y
872[6692005a_405a603b] dp2acc.mixed.high r22.z, r14.w, r9.x, r22.z
873[66948077_40766077] dp2acc.mixed.high r29.w, r29.w, r10.y, r29.z
874[668b805e_405e6078] dp2acc.mixed.high r23.z, r30.x, r5.w, r23.z
875[66b58059_40596002] dp2acc.mixed.high r22.y, r0.z, r26.w, r22.y
876[200cc002_00000039] mov.u32u32 r0.z, r14.y
877[668b805a_005a603c] dp2acc.mixed.low r22.z, r15.x, r5.w, r22.z
878[76b5801c_001c6042] (sy)dp2acc.mixed.low r7.x, r16.z, r26.w, r7.x
879[66928059_0059603a] dp2acc.mixed.low r22.y, r14.z, r9.y, r22.y
880[66b98039_403f6002] dp2acc.mixed.high r14.y, r0.z, r28.w, r15.w
881[200cc002_0000003b] mov.u32u32 r0.z, r14.w
882[66b5806b_401c6042] dp2acc.mixed.high r26.w, r16.z, r26.w, r7.x
883[66928059_4059603a] dp2acc.mixed.high r22.y, r14.z, r9.y, r22.y
884[200cc015_00000042] mov.u32u32 r5.y, r16.z
885[668f805b_005b6002] dp2acc.mixed.low r22.w, r0.z, r7.w, r22.w
886[200cc002_0000003b] mov.u32u32 r0.z, r14.w
887[66b9803e_003e6042] dp2acc.mixed.low r15.z, r16.z, r28.w, r15.z
888[6697006e_006e6015] dp2acc.mixed.low r27.z, r5.y, r11.z, r27.z
889[200cc015_00000042] mov.u32u32 r5.y, r16.z
890[66938059_00596002] dp2acc.mixed.low r22.y, r0.z, r9.w, r22.y
891[200cc002_0000003b] mov.u32u32 r0.z, r14.w
892[66940039_0039603a] dp2acc.mixed.low r14.y, r14.z, r10.x, r14.y
893[6697002e_406e6015] dp2acc.mixed.high r11.z, r5.y, r11.z, r27.z
894[200cc015_00000042] mov.u32u32 r5.y, r16.z
895[668f805b_405b6002] dp2acc.mixed.high r22.w, r0.z, r7.w, r22.w
896[200cc002_0000003b] mov.u32u32 r0.z, r14.w
897[668c802e_002e6043] dp2acc.mixed.low r11.z, r16.w, r6.y, r11.z
898[66aa0016_00166015] dp2acc.mixed.low r5.z, r5.y, r21.x, r5.z
899[200cc015_00000042] mov.u32u32 r5.y, r16.z
900[66938059_40596002] dp2acc.mixed.high r22.y, r0.z, r9.w, r22.y
901[200cc002_00000043] mov.u32u32 r0.z, r16.w
902[66b98042_403e6042] dp2acc.mixed.high r16.z, r16.z, r28.w, r15.z
903[668c8019_402e6043] dp2acc.mixed.high r6.y, r16.w, r6.y, r11.z
904[66b7805b_005b603c] dp2acc.mixed.low r22.w, r15.x, r27.w, r22.w
905[6692806b_006b6002] dp2acc.mixed.low r26.w, r0.z, r9.y, r26.w
906[200cc002_00000043] mov.u32u32 r0.z, r16.w
907[668f8019_00196044] dp2acc.mixed.low r6.y, r17.x, r7.w, r6.y
908[66aa0054_40166015] dp2acc.mixed.high r21.x, r5.y, r21.x, r5.z
909[66b7805b_405b603c] dp2acc.mixed.high r22.w, r15.x, r27.w, r22.w
910[66928025_406b6002] dp2acc.mixed.high r9.y, r0.z, r9.y, r26.w
911[c0060068_04d980fb] ldg.a.u32 r26.x, g[r25.z+(r31.y<<2)], 4
912[c0060079_04d980fd] ldg.a.u32 r30.y, g[r25.z+(r31.z<<2)], 4
913[c006003d_04d980ff] ldg.a.u32 r15.y, g[r25.z+(r31.w<<2)], 4
914[668f801f_40196044] dp2acc.mixed.high r7.w, r17.x, r7.w, r6.y
915[200cc002_00000045] mov.u32u32 r0.z, r17.y
916[668e8059_0059603c] dp2acc.mixed.low r22.y, r15.x, r7.y, r22.y
917[66938025_00256044] dp2acc.mixed.low r9.y, r17.x, r9.w, r9.y
918[66940042_00426043] dp2acc.mixed.low r16.z, r16.w, r10.x, r16.z
919[66b7801f_001f6002] dp2acc.mixed.low r7.w, r0.z, r27.w, r7.w
920[200cc002_00000045] mov.u32u32 r0.z, r17.y
921[66938027_40256044] dp2acc.mixed.high r9.w, r17.x, r9.w, r9.y
922[66918054_00546043] dp2acc.mixed.low r21.x, r16.w, r8.w, r21.x
923[6694003a_4039603a] dp2acc.mixed.high r14.z, r14.z, r10.x, r14.y
924[66b7806f_401f6002] dp2acc.mixed.high r27.w, r0.z, r27.w, r7.w
925[200cc002_00000045] mov.u32u32 r0.z, r17.y
926[668e8059_4059603c] dp2acc.mixed.high r22.y, r15.x, r7.y, r22.y
927[66918023_40546043] dp2acc.mixed.high r8.w, r16.w, r8.w, r21.x
928[66940043_40426043] dp2acc.mixed.high r16.w, r16.w, r10.x, r16.z
929[668e8027_00276002] dp2acc.mixed.low r9.w, r0.z, r7.y, r9.w
930[200cc002_00000045] mov.u32u32 r0.z, r17.y
931[6694803a_003a603b] dp2acc.mixed.low r14.z, r14.w, r10.y, r14.z
932[66920023_00236044] dp2acc.mixed.low r8.w, r17.x, r9.x, r8.w
933[66948043_00436044] dp2acc.mixed.low r16.w, r17.x, r10.y, r16.w
934[668e801d_40276002] dp2acc.mixed.high r7.y, r0.z, r7.y, r9.w
935[6694803b_403a603b] dp2acc.mixed.high r14.w, r14.w, r10.y, r14.z
936[66920024_40236044] dp2acc.mixed.high r9.x, r17.x, r9.x, r8.w
937[66948044_40436044] dp2acc.mixed.high r17.x, r17.x, r10.y, r16.w
938[66908077_00776078] dp2acc.mixed.low r29.w, r30.x, r8.y, r29.w
939[6690803b_003b603c] dp2acc.mixed.low r14.w, r15.x, r8.y, r14.w
940[668b8024_00246045] dp2acc.mixed.low r9.x, r17.y, r5.w, r9.x
941[66908044_00446045] dp2acc.mixed.low r17.x, r17.y, r8.y, r17.x
942[668b805a_405a603c] dp2acc.mixed.high r22.z, r15.x, r5.w, r22.z
943[66908078_40776078] dp2acc.mixed.high r30.x, r30.x, r8.y, r29.w
944[6690803c_403b603c] dp2acc.mixed.high r15.x, r15.x, r8.y, r14.w
945[668b8017_40246045] dp2acc.mixed.high r5.w, r17.y, r5.w, r9.x
946[66908045_40446045] dp2acc.mixed.high r17.y, r17.y, r8.y, r17.x
947[76950063_00636068] (sy)dp2acc.mixed.low r24.w, r26.x, r10.z, r24.w
948[66aa8062_00626068] dp2acc.mixed.low r24.z, r26.x, r21.y, r24.z
949[66b60061_00616068] dp2acc.mixed.low r24.y, r26.x, r27.x, r24.y
950[66ba0049_00496068] dp2acc.mixed.low r18.y, r26.x, r29.x, r18.y
951[66950063_40636068] dp2acc.mixed.high r24.w, r26.x, r10.z, r24.w
952[66aa8062_40626068] dp2acc.mixed.high r24.z, r26.x, r21.y, r24.z
953[66b60061_40616068] dp2acc.mixed.high r24.y, r26.x, r27.x, r24.y
954[66ba0068_40496068] dp2acc.mixed.high r26.x, r26.x, r29.x, r18.y
955[c0060046_04d98003] ldg.a.u32 r17.z, g[r25.z+(r0.y<<2)], 4
956[66b6005d_005d6079] dp2acc.mixed.low r23.y, r30.y, r27.x, r23.y
957[200cc002_00000069] mov.u32u32 r0.z, r26.y
958[66b60059_0059603d] dp2acc.mixed.low r22.y, r15.y, r27.x, r22.y
959[66aa805e_005e6079] dp2acc.mixed.low r23.z, r30.y, r21.y, r23.z
960[66b6005d_405d6079] dp2acc.mixed.high r23.y, r30.y, r27.x, r23.y
961[66958063_00636002] dp2acc.mixed.low r24.w, r0.z, r10.w, r24.w
962[200cc002_00000069] mov.u32u32 r0.z, r26.y
963[66b60059_4059603d] dp2acc.mixed.high r22.y, r15.y, r27.x, r22.y
964[6698005d_005d607a] dp2acc.mixed.low r23.y, r30.z, r12.x, r23.y
965[66aa805e_405e6079] dp2acc.mixed.high r23.z, r30.y, r21.y, r23.z
966[66958063_40636002] dp2acc.mixed.high r24.w, r0.z, r10.w, r24.w
967[200cc002_0000007b] mov.u32u32 r0.z, r30.w
968[6698005d_405d607a] dp2acc.mixed.high r23.y, r30.z, r12.x, r23.y
969[66980059_0059603e] dp2acc.mixed.low r22.y, r15.z, r12.x, r22.y
970[6695005f_005f6079] dp2acc.mixed.low r23.w, r30.y, r10.z, r23.w
971[6695005b_005b603d] dp2acc.mixed.low r22.w, r15.y, r10.z, r22.w
972[6698805d_005d6002] dp2acc.mixed.low r23.y, r0.z, r12.y, r23.y
973[200cc002_0000007b] mov.u32u32 r0.z, r30.w
974[66980059_4059603e] dp2acc.mixed.high r22.y, r15.z, r12.x, r22.y
975[66aa805a_005a603d] dp2acc.mixed.low r22.z, r15.y, r21.y, r22.z
976[66ba0078_00786079] dp2acc.mixed.low r30.x, r30.y, r29.x, r30.x
977[6698805d_405d6002] dp2acc.mixed.high r23.y, r0.z, r12.y, r23.y
978[200cc002_0000003f] mov.u32u32 r0.z, r15.w
979[66ba003c_003c603d] dp2acc.mixed.low r15.x, r15.y, r29.x, r15.x
980[6696805e_005e607a] dp2acc.mixed.low r23.z, r30.z, r11.y, r23.z
981[6695005f_405f6079] dp2acc.mixed.high r23.w, r30.y, r10.z, r23.w
982[66988059_00596002] dp2acc.mixed.low r22.y, r0.z, r12.y, r22.y
983[200cc002_0000003f] mov.u32u32 r0.z, r15.w
984[6695005b_405b603d] dp2acc.mixed.high r22.w, r15.y, r10.z, r22.w
985[66aa805a_405a603d] dp2acc.mixed.high r22.z, r15.y, r21.y, r22.z
986[6696805e_405e607a] dp2acc.mixed.high r23.z, r30.z, r11.y, r23.z
987[66ba0079_40786079] dp2acc.mixed.high r30.y, r30.y, r29.x, r30.x
988[66988059_40596002] dp2acc.mixed.high r22.y, r0.z, r12.y, r22.y
989[66ba003d_403c603d] dp2acc.mixed.high r15.y, r15.y, r29.x, r15.x
990[66968062_00626069] dp2acc.mixed.low r24.z, r26.y, r11.y, r24.z
991[66980061_00616069] dp2acc.mixed.low r24.y, r26.y, r12.x, r24.y
992[66998068_00686069] dp2acc.mixed.low r26.x, r26.y, r12.w, r26.x
993[6695805f_005f607a] dp2acc.mixed.low r23.w, r30.z, r10.w, r23.w
994[6695805b_005b603e] dp2acc.mixed.low r22.w, r15.z, r10.w, r22.w
995[6696805a_005a603e] dp2acc.mixed.low r22.z, r15.z, r11.y, r22.z
996[6697805e_005e607b] dp2acc.mixed.low r23.z, r30.w, r11.w, r23.z
997[66998079_0079607a] dp2acc.mixed.low r30.y, r30.z, r12.w, r30.y
998[6699803d_003d603e] dp2acc.mixed.low r15.y, r15.z, r12.w, r15.y
999[200cc015_0000007c] mov.u32u32 r5.y, r31.x
1000[66968062_40626069] dp2acc.mixed.high r24.z, r26.y, r11.y, r24.z
1001[66980061_40616069] dp2acc.mixed.high r24.y, r26.y, r12.x, r24.y
1002[6695805f_405f607a] dp2acc.mixed.high r23.w, r30.z, r10.w, r23.w
1003[6695805b_405b603e] dp2acc.mixed.high r22.w, r15.z, r10.w, r22.w
1004[6696805a_405a603e] dp2acc.mixed.high r22.z, r15.z, r11.y, r22.z
1005[6697805e_405e607b] dp2acc.mixed.high r23.z, r30.w, r11.w, r23.z
1006[66998069_40686069] dp2acc.mixed.high r26.y, r26.y, r12.w, r26.x
1007[6699807a_4079607a] dp2acc.mixed.high r30.z, r30.z, r12.w, r30.y
1008[6699803e_403d603e] dp2acc.mixed.high r15.z, r15.z, r12.w, r15.y
1009[66960063_0063606a] dp2acc.mixed.low r24.w, r26.z, r11.x, r24.w
1010[66978062_0062606a] dp2acc.mixed.low r24.z, r26.z, r11.w, r24.z
1011[66988061_0061606a] dp2acc.mixed.low r24.y, r26.z, r12.y, r24.y
1012[6696005f_005f607b] dp2acc.mixed.low r23.w, r30.w, r11.x, r23.w
1013[6696005b_005b603f] dp2acc.mixed.low r22.w, r15.w, r11.x, r22.w
1014[6697805a_005a603f] dp2acc.mixed.low r22.z, r15.w, r11.w, r22.z
1015[668c005e_005e6015] dp2acc.mixed.low r23.z, r5.y, r6.x, r23.z
1016[669a0069_0069606a] dp2acc.mixed.low r26.y, r26.z, r13.x, r26.y
1017[669a007a_007a607b] dp2acc.mixed.low r30.z, r30.w, r13.x, r30.z
1018[669a003e_003e603f] dp2acc.mixed.low r15.z, r15.w, r13.x, r15.z
1019[200cc015_0000007c] mov.u32u32 r5.y, r31.x
1020[66960063_4063606a] dp2acc.mixed.high r24.w, r26.z, r11.x, r24.w
1021[66978062_4062606a] dp2acc.mixed.high r24.z, r26.z, r11.w, r24.z
1022[66988061_4061606a] dp2acc.mixed.high r24.y, r26.z, r12.y, r24.y
1023[6696005f_405f607b] dp2acc.mixed.high r23.w, r30.w, r11.x, r23.w
1024[6696005b_405b603f] dp2acc.mixed.high r22.w, r15.w, r11.x, r22.w
1025[6697805a_405a603f] dp2acc.mixed.high r22.z, r15.w, r11.w, r22.z
1026[668c005e_405e6015] dp2acc.mixed.high r23.z, r5.y, r6.x, r23.z
1027[669a006a_4069606a] dp2acc.mixed.high r26.z, r26.z, r13.x, r26.y
1028[669a007b_407a607b] dp2acc.mixed.high r30.w, r30.w, r13.x, r30.z
1029[669a003f_403e603f] dp2acc.mixed.high r15.w, r15.w, r13.x, r15.z
1030[200cc015_00000040] mov.u32u32 r5.y, r16.x
1031[668f005d_005d607c] dp2acc.mixed.low r23.y, r31.x, r7.z, r23.y
1032[668f0059_00596040] dp2acc.mixed.low r22.y, r16.x, r7.z, r22.y
1033[66b80063_0063606b] dp2acc.mixed.low r24.w, r26.w, r28.x, r24.w
1034[668c0062_0062606b] dp2acc.mixed.low r24.z, r26.w, r6.x, r24.z
1035[668f0061_0061606b] dp2acc.mixed.low r24.y, r26.w, r7.z, r24.y
1036[66b8005f_005f607c] dp2acc.mixed.low r23.w, r31.x, r28.x, r23.w
1037[66b8005b_005b6040] dp2acc.mixed.low r22.w, r16.x, r28.x, r22.w
1038[6691006a_006a606b] dp2acc.mixed.low r26.z, r26.w, r8.z, r26.z
1039[6691007b_007b607c] dp2acc.mixed.low r30.w, r31.x, r8.z, r30.w
1040[6691003f_003f6040] dp2acc.mixed.low r15.w, r16.x, r8.z, r15.w
1041[668c005a_005a6015] dp2acc.mixed.low r22.z, r5.y, r6.x, r22.z
1042[200cc015_00000040] mov.u32u32 r5.y, r16.x
1043[668f005d_405d607c] dp2acc.mixed.high r23.y, r31.x, r7.z, r23.y
1044[7695006f_006f6046] (sy)dp2acc.mixed.low r27.w, r17.z, r10.z, r27.w
1045[66aa8017_00176046] dp2acc.mixed.low r5.w, r17.z, r21.y, r5.w
1046[66b6001d_001d6046] dp2acc.mixed.low r7.y, r17.z, r27.x, r7.y
1047[66ba0045_00456046] dp2acc.mixed.low r17.y, r17.z, r29.x, r17.y
1048[200cc002_00000047] mov.u32u32 r0.z, r17.w
1049[6695002a_406f6046] dp2acc.mixed.high r10.z, r17.z, r10.z, r27.w
1050[66aa8055_40176046] dp2acc.mixed.high r21.y, r17.z, r21.y, r5.w
1051[66b6006c_401d6046] dp2acc.mixed.high r27.x, r17.z, r27.x, r7.y
1052[66ba0046_40456046] dp2acc.mixed.high r17.z, r17.z, r29.x, r17.y
1053[6695802a_002a6047] dp2acc.mixed.low r10.z, r17.w, r10.w, r10.z
1054[66968055_00556002] dp2acc.mixed.low r21.y, r0.z, r11.y, r21.y
1055[6698006c_006c6047] dp2acc.mixed.low r27.x, r17.w, r12.x, r27.x
1056[66998046_00466047] dp2acc.mixed.low r17.z, r17.w, r12.w, r17.z
1057[200cc002_00000047] mov.u32u32 r0.z, r17.w
1058[6695802b_402a6047] dp2acc.mixed.high r10.w, r17.w, r10.w, r10.z
1059[66980030_406c6047] dp2acc.mixed.high r12.x, r17.w, r12.x, r27.x
1060[66998047_40466047] dp2acc.mixed.high r17.w, r17.w, r12.w, r17.z
1061[6696802d_40556002] dp2acc.mixed.high r11.y, r0.z, r11.y, r21.y
1062[6696002b_002b6048] dp2acc.mixed.low r10.w, r18.x, r11.x, r10.w
1063[66988030_00306048] dp2acc.mixed.low r12.x, r18.x, r12.y, r12.x
1064[669a0047_00476048] dp2acc.mixed.low r17.w, r18.x, r13.x, r17.w
1065[6697802d_002d6048] dp2acc.mixed.low r11.y, r18.x, r11.w, r11.y
1066[6696002c_402b6048] dp2acc.mixed.high r11.x, r18.x, r11.x, r10.w
1067[66988031_40306048] dp2acc.mixed.high r12.y, r18.x, r12.y, r12.x
1068[668f0059_40596040] dp2acc.mixed.high r22.y, r16.x, r7.z, r22.y
1069[6697802f_402d6048] dp2acc.mixed.high r11.w, r18.x, r11.w, r11.y
1070[669a0048_40476048] dp2acc.mixed.high r18.x, r18.x, r13.x, r17.w
1071[66b8002c_002c6049] dp2acc.mixed.low r11.x, r18.y, r28.x, r11.x
1072[668f0031_00316049] dp2acc.mixed.low r12.y, r18.y, r7.z, r12.y
1073[668c002f_002f6049] dp2acc.mixed.low r11.w, r18.y, r6.x, r11.w
1074[66910048_00486049] dp2acc.mixed.low r18.x, r18.y, r8.z, r18.x
1075[66b80063_4063606b] dp2acc.mixed.high r24.w, r26.w, r28.x, r24.w
1076[668c0062_4062606b] dp2acc.mixed.high r24.z, r26.w, r6.x, r24.z
1077[668f0061_4061606b] dp2acc.mixed.high r24.y, r26.w, r7.z, r24.y
1078[66b8005f_405f607c] dp2acc.mixed.high r23.w, r31.x, r28.x, r23.w
1079[66b8005b_405b6040] dp2acc.mixed.high r22.w, r16.x, r28.x, r22.w
1080[66910060_406a606b] dp2acc.mixed.high r24.x, r26.w, r8.z, r26.z
1081[6691005c_407b607c] dp2acc.mixed.high r23.x, r31.x, r8.z, r30.w
1082[66910058_403f6040] dp2acc.mixed.high r22.x, r16.x, r8.z, r15.w
1083[668c005a_405a6015] dp2acc.mixed.high r22.z, r5.y, r6.x, r22.z
1084[66b80057_402c6049] dp2acc.mixed.high r21.w, r18.y, r28.x, r11.x
1085[668f0055_40316049] dp2acc.mixed.high r21.y, r18.y, r7.z, r12.y
1086[668c0056_402f6049] dp2acc.mixed.high r21.z, r18.y, r6.x, r11.w
1087[66910054_40486049] dp2acc.mixed.high r21.x, r18.y, r8.z, r18.x
1088[00a00000_00000002] br p0.y, #l1090
1089[01000000_fffffd1c] jump #l349
1090[421000cc_200100cc] l1090:
1090[421000cc_200100cc] add.u r51.x, r51.x, 1
1091[42500063_00cd0063] sub.u r24.w, r24.w, r51.y
1092[42500062_00cd0062] sub.u r24.z, r24.z, r51.y
1093[42500061_00cd0061] sub.u r24.y, r24.y, r51.y
1094[42500060_00cd0060] sub.u r24.x, r24.x, r51.y
1095[4250005f_00c2005f] sub.u r23.w, r23.w, r48.z
1096[4250005e_00c2005e] sub.u r23.z, r23.z, r48.z
1097[4250005d_00c2005d] sub.u r23.y, r23.y, r48.z
1098[4250005c_00c2005c] sub.u r23.x, r23.x, r48.z
1099[4250005b_00d2005b] sub.u r22.w, r22.w, r52.z
1100[4250005a_00d2005a] sub.u r22.z, r22.z, r52.z
1101[42500059_00d20059] sub.u r22.y, r22.y, r52.z
1102[42500058_00d20058] sub.u r22.x, r22.x, r52.z
1103[42500057_00d50057] sub.u r21.w, r21.w, r53.y
1104[42500056_00d50056] sub.u r21.z, r21.z, r53.y
1105[42500055_00d50055] sub.u r21.y, r21.y, r53.y
1106[42500054_00d50054] sub.u r21.x, r21.x, r53.y
1107[40700b64_0026004e] (rpt3)mul.f r25.x, (r)r19.z, r9.z
1108[40700b68_0038004e] (rpt3)mul.f r26.x, (r)r19.z, r14.x
1109[40700b6c_0041004e] (rpt3)mul.f r27.x, (r)r19.z, r16.y
1110[20144063_00000063] cov.s32f32 r24.w, r24.w
1111[20144062_00000062] cov.s32f32 r24.z, r24.z
1112[20144061_00000061] cov.s32f32 r24.y, r24.y
1113[20144060_00000060] cov.s32f32 r24.x, r24.x
1114[2014405f_0000005f] cov.s32f32 r23.w, r23.w
1115[2014405e_0000005e] cov.s32f32 r23.z, r23.z
1116[2014405d_0000005d] cov.s32f32 r23.y, r23.y
1117[2014405c_0000005c] cov.s32f32 r23.x, r23.x
1118[2014405b_0000005b] cov.s32f32 r22.w, r22.w
1119[2014405a_0000005a] cov.s32f32 r22.z, r22.z
1120[20144059_00000059] cov.s32f32 r22.y, r22.y
1121[20144058_00000058] cov.s32f32 r22.x, r22.x
1122[20144057_00000057] cov.s32f32 r21.w, r21.w
1123[20144056_00000056] cov.s32f32 r21.z, r21.z
1124[20144055_00000055] cov.s32f32 r21.y, r21.y
1125[20144054_00000054] cov.s32f32 r21.x, r21.x
1126[40700b4e_004a004e] (rpt3)mul.f r19.z, (r)r19.z, r18.z
1127[63b20014_00140063] mad.f32 r5.x, r24.w, r25.x, r5.x
1128[63b28010_00100062] mad.f32 r4.x, r24.z, r25.y, r4.x
1129[63b3000c_000c0061] mad.f32 r3.x, r24.y, r25.z, r3.x
1130[63b38008_00080060] mad.f32 r2.x, r24.x, r25.w, r2.x
1131[63b40013_0013005f] mad.f32 r4.w, r23.w, r26.x, r4.w
1132[63b4800f_000f005e] mad.f32 r3.w, r23.z, r26.y, r3.w
1133[63b5000b_000b005d] mad.f32 r2.w, r23.y, r26.z, r2.w
1134[63b58007_0007005c] mad.f32 r1.w, r23.x, r26.w, r1.w
1135[63b60012_0012005b] mad.f32 r4.z, r22.w, r27.x, r4.z
1136[63b6800e_000e005a] mad.f32 r3.z, r22.z, r27.y, r3.z
1137[63b7000a_000a0059] mad.f32 r2.z, r22.y, r27.z, r2.z
1138[63b78006_00060058] mad.f32 r1.z, r22.x, r27.w, r1.z
1139[63a70011_00110057] mad.f32 r4.y, r21.w, r19.z, r4.y
1140[63a7800d_000d0056] mad.f32 r3.y, r21.z, r19.w, r3.y
1141[63a80009_00090055] mad.f32 r2.y, r21.y, r20.x, r2.y
1142[63a88005_00050054] mad.f32 r1.y, r21.x, r20.y, r1.y
1143[01000000_fffffbb1] jump #l40
1144[429000f8_100a0004] l1144:
1144[429000f8_100a0004] cmps.u.lt p0.x, r1.x, c2.z
1145[42984802_100a0004] (nop3) cmps.u.lt hr0.z, r1.x, c2.z
1146[00000100_00000000] (rpt1)nop
1147[06820000_00000000] predt
1148[46f000c5_2010100c] shr.b r49.y, c3.x, 16
1149[465000c9_100c00c1] mull.u r50.y, r48.y, c3.x
1150[46f000ca_201000c1] shr.b r50.z, r48.y, 16
1151[465000c5_00c500c1] mull.u r49.y, r48.y, r49.y
1152[465000ca_00ca100c] mull.u r50.z, c3.x, r50.z
1153[46d000c5_201000c5] shl.b r49.y, r49.y, 16
1154[46d000ca_201000ca] shl.b r50.z, r50.z, 16
1155[421000c5_00c900c5] add.u r49.y, r49.y, r50.y
1156[421000ca_00c500ca] add.u r50.z, r50.z, r49.y
1157[46d00002_20020000] shl.b r0.z, r0.x, 2
1158[202cc015_00000006] mov.u32u32 r5.y, c1.z
1159[202cc016_00000007] mov.u32u32 r5.z, c1.w
1160[00000000_00000000] nop
1161[42181802_000200ca] (ss)(nop3) add.u r0.z, r50.z, r0.z
1162[00000200_00000000] (rpt2)nop
1163[c0d62b02_01800028] stg.a.u32 g[r5.y+(r0.z<<2)], r5.x, 1
1164[07820000_00000000] prede
1165[00000600_00000000] (rpt6)nop
1166[42100017_20010004] add.u r5.w, r1.x, 1
1167[42100018_20020004] add.u r6.x, r1.x, 2
1168[42100819_20030004] (nop1) add.u r6.y, r1.x, 3
1169[429000f8_100a0017] cmps.u.lt p0.x, r5.w, c2.z
1170[4290402e_100a0017] cmps.u.lt hr11.z, r5.w, c2.z
1171[42904034_100a0019] cmps.u.lt hr13.x, r6.y, c2.z
1172[4298482f_100a0018] (nop3) cmps.u.lt hr11.w, r6.x, c2.z
1173[06820000_00000000] predt
1174[46f000cb_2010100c] shr.b r50.w, c3.x, 16
1175[465000cc_100c00c1] mull.u r51.x, r48.y, c3.x
1176[46f000cd_201000c1] shr.b r51.y, r48.y, 16
1177[465000cb_00cb00c1] mull.u r50.w, r48.y, r50.w
1178[465000cd_00cd100c] mull.u r51.y, c3.x, r51.y
1179[46d000cb_201000cb] shl.b r50.w, r50.w, 16
1180[46d000cd_201000cd] shl.b r51.y, r51.y, 16
1181[421000cb_00cc00cb] add.u r50.w, r50.w, r51.x
1182[421000cd_00cb00cd] add.u r51.y, r51.y, r50.w
1183[421000cd_200100cd] add.u r51.y, r51.y, 1
1184[46d0001b_20020000] shl.b r6.w, r0.x, 2
1185[202cc01c_00000006] mov.u32u32 r7.x, c1.z
1186[202cc01d_00000007] mov.u32u32 r7.y, c1.w
1187[00000000_00000000] nop
1188[4218181b_001b00cd] (ss)(nop3) add.u r6.w, r51.y, r6.w
1189[00000200_00000000] (rpt2)nop
1190[c0d6391b_01800020] stg.a.u32 g[r7.x+(r6.w<<2)], r4.x, 1
1191[07820000_00000000] prede
1192[00000600_00000000] (rpt6)nop
1193[429808f8_100a0018] (nop3) cmps.u.lt p0.x, r6.x, c2.z
1194[00000200_00000000] (rpt2)nop
1195[06820000_00000000] predt
1196[46f000ce_2010100c] shr.b r51.z, c3.x, 16
1197[465000cf_100c00c1] mull.u r51.w, r48.y, c3.x
1198[46f000d0_201000c1] shr.b r52.x, r48.y, 16
1199[465000ce_00ce00c1] mull.u r51.z, r48.y, r51.z
1200[465000d0_00d0100c] mull.u r52.x, c3.x, r52.x
1201[46d000ce_201000ce] shl.b r51.z, r51.z, 16
1202[46d000d0_201000d0] shl.b r52.x, r52.x, 16
1203[421000ce_00cf00ce] add.u r51.z, r51.z, r51.w
1204[421000d0_00ce00d0] add.u r52.x, r52.x, r51.z
1205[421000d0_200200d0] add.u r52.x, r52.x, 2
1206[46d0001e_20020000] shl.b r7.z, r0.x, 2
1207[202cc01f_00000006] mov.u32u32 r7.w, c1.z
1208[202cc020_00000007] mov.u32u32 r8.x, c1.w
1209[00000000_00000000] nop
1210[4218181e_001e00d0] (ss)(nop3) add.u r7.z, r52.x, r7.z
1211[00000200_00000000] (rpt2)nop
1212[c0d63f1e_01800018] stg.a.u32 g[r7.w+(r7.z<<2)], r3.x, 1
1213[07820000_00000000] prede
1214[00000600_00000000] (rpt6)nop
1215[429808f8_100a0019] (nop3) cmps.u.lt p0.x, r6.y, c2.z
1216[00000200_00000000] (rpt2)nop
1217[06820000_00000000] predt
1218[46f000d1_2010100c] shr.b r52.y, c3.x, 16
1219[465000d2_100c00c1] mull.u r52.z, r48.y, c3.x
1220[465000d1_00d100c1] mull.u r52.y, r48.y, r52.y
1221[46d000d1_201000d1] shl.b r52.y, r52.y, 16
1222[46f000c1_201000c1] shr.b r48.y, r48.y, 16
1223[421000d1_00d200d1] add.u r52.y, r52.y, r52.z
1224[465000c1_00c1100c] mull.u r48.y, c3.x, r48.y
1225[46d000c1_201000c1] shl.b r48.y, r48.y, 16
1226[421000c1_00d100c1] add.u r48.y, r48.y, r52.y
1227[421000c1_200300c1] add.u r48.y, r48.y, 3
1228[46d00021_20020000] shl.b r8.y, r0.x, 2
1229[202cc022_00000006] mov.u32u32 r8.z, c1.z
1230[202cc023_00000007] mov.u32u32 r8.w, c1.w
1231[00000000_00000000] nop
1232[42181821_002100c1] (ss)(nop3) add.u r8.y, r48.y, r8.y
1233[00000200_00000000] (rpt2)nop
1234[c0d64521_01800010] stg.a.u32 g[r8.z+(r8.y<<2)], r2.x, 1
1235[07820000_00000000] prede
1236[00000600_00000000] (rpt6)nop
1237[42904ac0_100b00c6] (rpt2)cmps.u.lt hr48.x, (r)r49.z, c2.w
1238[438818f8_000200c0] (ss)(nop3) and.b p0.x, hr48.x, hr0.z
1239[00000200_00000000] (rpt2)nop
1240[06820000_00000000] predt
1241[46f000c2_2010100c] shr.b r48.z, c3.x, 16
1242[465000c3_100c00c6] mull.u r48.w, r49.z, c3.x
1243[46f000c4_201000c6] shr.b r49.x, r49.z, 16
1244[465000c2_00c200c6] mull.u r48.z, r49.z, r48.z
1245[465000c4_00c4100c] mull.u r49.x, c3.x, r49.x
1246[46d000c2_201000c2] shl.b r48.z, r48.z, 16
1247[46d000c4_201000c4] shl.b r49.x, r49.x, 16
1248[421000c2_00c300c2] add.u r48.z, r48.z, r48.w
1249[421000c4_00c200c4] add.u r49.x, r49.x, r48.z
1250[46d00024_20020000] shl.b r9.x, r0.x, 2
1251[202cc025_00000006] mov.u32u32 r9.y, c1.z
1252[202cc026_00000007] mov.u32u32 r9.z, c1.w
1253[00000000_00000000] nop
1254[42181824_002400c4] (ss)(nop3) add.u r9.x, r49.x, r9.x
1255[00000200_00000000] (rpt2)nop
1256[c0d64b24_01800026] stg.a.u32 g[r9.y+(r9.x<<2)], r4.w, 1
1257[07820000_00000000] prede
1258[00000600_00000000] (rpt6)nop
1259[438808f8_002e00c0] (nop3) and.b p0.x, hr48.x, hr11.z
1260[00000200_00000000] (rpt2)nop
1261[06820000_00000000] predt
1262[46f000c5_2010100c] shr.b r49.y, c3.x, 16
1263[465000c9_100c00c6] mull.u r50.y, r49.z, c3.x
1264[46f000ca_201000c6] shr.b r50.z, r49.z, 16
1265[465000c5_00c500c6] mull.u r49.y, r49.z, r49.y
1266[465000ca_00ca100c] mull.u r50.z, c3.x, r50.z
1267[46d000c5_201000c5] shl.b r49.y, r49.y, 16
1268[46d000ca_201000ca] shl.b r50.z, r50.z, 16
1269[421000c5_00c900c5] add.u r49.y, r49.y, r50.y
1270[421000ca_00c500ca] add.u r50.z, r50.z, r49.y
1271[421000ca_200100ca] add.u r50.z, r50.z, 1
1272[46d00027_20020000] shl.b r9.w, r0.x, 2
1273[202cc028_00000006] mov.u32u32 r10.x, c1.z
1274[202cc029_00000007] mov.u32u32 r10.y, c1.w
1275[00000000_00000000] nop
1276[42181827_002700ca] (ss)(nop3) add.u r9.w, r50.z, r9.w
1277[00000200_00000000] (rpt2)nop
1278[c0d65127_0180001e] stg.a.u32 g[r10.x+(r9.w<<2)], r3.w, 1
1279[07820000_00000000] prede
1280[00000600_00000000] (rpt6)nop
1281[438808f8_002f00c0] (nop3) and.b p0.x, hr48.x, hr11.w
1282[00000200_00000000] (rpt2)nop
1283[06820000_00000000] predt
1284[46f000cb_2010100c] shr.b r50.w, c3.x, 16
1285[465000cc_100c00c6] mull.u r51.x, r49.z, c3.x
1286[46f000cd_201000c6] shr.b r51.y, r49.z, 16
1287[465000cb_00cb00c6] mull.u r50.w, r49.z, r50.w
1288[465000cd_00cd100c] mull.u r51.y, c3.x, r51.y
1289[46d000cb_201000cb] shl.b r50.w, r50.w, 16
1290[46d000cd_201000cd] shl.b r51.y, r51.y, 16
1291[421000cb_00cc00cb] add.u r50.w, r50.w, r51.x
1292[421000cd_00cb00cd] add.u r51.y, r51.y, r50.w
1293[421000cd_200200cd] add.u r51.y, r51.y, 2
1294[46d0002a_20020000] shl.b r10.z, r0.x, 2
1295[202cc02b_00000006] mov.u32u32 r10.w, c1.z
1296[202cc02c_00000007] mov.u32u32 r11.x, c1.w
1297[00000000_00000000] nop
1298[4218182a_002a00cd] (ss)(nop3) add.u r10.z, r51.y, r10.z
1299[00000200_00000000] (rpt2)nop
1300[c0d6572a_01800016] stg.a.u32 g[r10.w+(r10.z<<2)], r2.w, 1
1301[07820000_00000000] prede
1302[00000600_00000000] (rpt6)nop
1303[438808f8_003400c0] (nop3) and.b p0.x, hr48.x, hr13.x
1304[00000200_00000000] (rpt2)nop
1305[06820000_00000000] predt
1306[46f000ce_2010100c] shr.b r51.z, c3.x, 16
1307[465000cf_100c00c6] mull.u r51.w, r49.z, c3.x
1308[465000ce_00ce00c6] mull.u r51.z, r49.z, r51.z
1309[46d000ce_201000ce] shl.b r51.z, r51.z, 16
1310[46f000c6_201000c6] shr.b r49.z, r49.z, 16
1311[421000ce_00cf00ce] add.u r51.z, r51.z, r51.w
1312[465000c6_00c6100c] mull.u r49.z, c3.x, r49.z
1313[46d000c6_201000c6] shl.b r49.z, r49.z, 16
1314[421000c6_00ce00c6] add.u r49.z, r49.z, r51.z
1315[421000c6_200300c6] add.u r49.z, r49.z, 3
1316[46d0002d_20020000] shl.b r11.y, r0.x, 2
1317[202cc02e_00000006] mov.u32u32 r11.z, c1.z
1318[202cc02f_00000007] mov.u32u32 r11.w, c1.w
1319[00000000_00000000] nop
1320[4218182d_002d00c6] (ss)(nop3) add.u r11.y, r49.z, r11.y
1321[00000200_00000000] (rpt2)nop
1322[c0d65d2d_0180000e] stg.a.u32 g[r11.z+(r11.y<<2)], r1.w, 1
1323[07820000_00000000] prede
1324[00000600_00000000] (rpt6)nop
1325[438808f8_000200c1] (nop3) and.b p0.x, hr48.y, hr0.z
1326[00000200_00000000] (rpt2)nop
1327[06820000_00000000] predt
1328[46f000d0_2010100c] shr.b r52.x, c3.x, 16
1329[465000d1_100c00c7] mull.u r52.y, r49.w, c3.x
1330[46f000d2_201000c7] shr.b r52.z, r49.w, 16
1331[465000d0_00d000c7] mull.u r52.x, r49.w, r52.x
1332[465000d2_00d2100c] mull.u r52.z, c3.x, r52.z
1333[46d000d0_201000d0] shl.b r52.x, r52.x, 16
1334[46d000d2_201000d2] shl.b r52.z, r52.z, 16
1335[421000d0_00d100d0] add.u r52.x, r52.x, r52.y
1336[421000d2_00d000d2] add.u r52.z, r52.z, r52.x
1337[46d00030_20020000] shl.b r12.x, r0.x, 2
1338[202cc031_00000006] mov.u32u32 r12.y, c1.z
1339[202cc032_00000007] mov.u32u32 r12.z, c1.w
1340[00000000_00000000] nop
1341[42181830_003000d2] (ss)(nop3) add.u r12.x, r52.z, r12.x
1342[00000200_00000000] (rpt2)nop
1343[c0d66330_01800024] stg.a.u32 g[r12.y+(r12.x<<2)], r4.z, 1
1344[07820000_00000000] prede
1345[00000600_00000000] (rpt6)nop
1346[438808f8_002e00c1] (nop3) and.b p0.x, hr48.y, hr11.z
1347[00000200_00000000] (rpt2)nop
1348[06820000_00000000] predt
1349[46f000d3_2010100c] shr.b r52.w, c3.x, 16
1350[465000d4_100c00c7] mull.u r53.x, r49.w, c3.x
1351[46f000d5_201000c7] shr.b r53.y, r49.w, 16
1352[465000d3_00d300c7] mull.u r52.w, r49.w, r52.w
1353[465000d5_00d5100c] mull.u r53.y, c3.x, r53.y
1354[46d000d3_201000d3] shl.b r52.w, r52.w, 16
1355[46d000d5_201000d5] shl.b r53.y, r53.y, 16
1356[421000d3_00d400d3] add.u r52.w, r52.w, r53.x
1357[421000d5_00d300d5] add.u r53.y, r53.y, r52.w
1358[421000d5_200100d5] add.u r53.y, r53.y, 1
1359[46d00033_20020000] shl.b r12.w, r0.x, 2
1360[202cc034_00000006] mov.u32u32 r13.x, c1.z
1361[202cc035_00000007] mov.u32u32 r13.y, c1.w
1362[00000000_00000000] nop
1363[42181833_003300d5] (ss)(nop3) add.u r12.w, r53.y, r12.w
1364[00000200_00000000] (rpt2)nop
1365[c0d66933_0180001c] stg.a.u32 g[r13.x+(r12.w<<2)], r3.z, 1
1366[07820000_00000000] prede
1367[00000600_00000000] (rpt6)nop
1368[438808f8_002f00c1] (nop3) and.b p0.x, hr48.y, hr11.w
1369[00000200_00000000] (rpt2)nop
1370[06820000_00000000] predt
1371[46f000d6_2010100c] shr.b r53.z, c3.x, 16
1372[465000d7_100c00c7] mull.u r53.w, r49.w, c3.x
1373[46f000d8_201000c7] shr.b r54.x, r49.w, 16
1374[465000d6_00d600c7] mull.u r53.z, r49.w, r53.z
1375[465000d8_00d8100c] mull.u r54.x, c3.x, r54.x
1376[46d000d6_201000d6] shl.b r53.z, r53.z, 16
1377[46d000d8_201000d8] shl.b r54.x, r54.x, 16
1378[421000d6_00d700d6] add.u r53.z, r53.z, r53.w
1379[421000d8_00d600d8] add.u r54.x, r54.x, r53.z
1380[421000d8_200200d8] add.u r54.x, r54.x, 2
1381[46d00036_20020000] shl.b r13.z, r0.x, 2
1382[202cc037_00000006] mov.u32u32 r13.w, c1.z
1383[202cc038_00000007] mov.u32u32 r14.x, c1.w
1384[00000000_00000000] nop
1385[42181836_003600d8] (ss)(nop3) add.u r13.z, r54.x, r13.z
1386[00000200_00000000] (rpt2)nop
1387[c0d66f36_01800014] stg.a.u32 g[r13.w+(r13.z<<2)], r2.z, 1
1388[07820000_00000000] prede
1389[00000600_00000000] (rpt6)nop
1390[438808f8_003400c1] (nop3) and.b p0.x, hr48.y, hr13.x
1391[00000200_00000000] (rpt2)nop
1392[06820000_00000000] predt
1393[46f000d9_2010100c] shr.b r54.y, c3.x, 16
1394[465000da_100c00c7] mull.u r54.z, r49.w, c3.x
1395[465000d9_00d900c7] mull.u r54.y, r49.w, r54.y
1396[46d000d9_201000d9] shl.b r54.y, r54.y, 16
1397[46f000c7_201000c7] shr.b r49.w, r49.w, 16
1398[421000d9_00da00d9] add.u r54.y, r54.y, r54.z
1399[465000c7_00c7100c] mull.u r49.w, c3.x, r49.w
1400[46d000c7_201000c7] shl.b r49.w, r49.w, 16
1401[421000c7_00d900c7] add.u r49.w, r49.w, r54.y
1402[421000c7_200300c7] add.u r49.w, r49.w, 3
1403[46d00039_20020000] shl.b r14.y, r0.x, 2
1404[202cc03a_00000006] mov.u32u32 r14.z, c1.z
1405[202cc03b_00000007] mov.u32u32 r14.w, c1.w
1406[00000000_00000000] nop
1407[42181839_003900c7] (ss)(nop3) add.u r14.y, r49.w, r14.y
1408[00000200_00000000] (rpt2)nop
1409[c0d67539_0180000c] stg.a.u32 g[r14.z+(r14.y<<2)], r1.z, 1
1410[07820000_00000000] prede
1411[00000600_00000000] (rpt6)nop
1412[438808f8_000200c2] (nop3) and.b p0.x, hr48.z, hr0.z
1413[00000200_00000000] (rpt2)nop
1414[06820000_00000000] predt
1415[46f000db_2010100c] shr.b r54.w, c3.x, 16
1416[465000dc_100c00c8] mull.u r55.x, r50.x, c3.x
1417[46f000dd_201000c8] shr.b r55.y, r50.x, 16
1418[465000db_00db00c8] mull.u r54.w, r50.x, r54.w
1419[465000dd_00dd100c] mull.u r55.y, c3.x, r55.y
1420[46d000db_201000db] shl.b r54.w, r54.w, 16
1421[46d000dd_201000dd] shl.b r55.y, r55.y, 16
1422[421000db_00dc00db] add.u r54.w, r54.w, r55.x
1423[421000dd_00db00dd] add.u r55.y, r55.y, r54.w
1424[46d0003c_20020000] shl.b r15.x, r0.x, 2
1425[202cc03d_00000006] mov.u32u32 r15.y, c1.z
1426[202cc03e_00000007] mov.u32u32 r15.z, c1.w
1427[00000000_00000000] nop
1428[4218183c_003c00dd] (ss)(nop3) add.u r15.x, r55.y, r15.x
1429[00000200_00000000] (rpt2)nop
1430[c0d67b3c_01800022] stg.a.u32 g[r15.y+(r15.x<<2)], r4.y, 1
1431[07820000_00000000] prede
1432[00000600_00000000] (rpt6)nop
1433[438808f8_002e00c2] (nop3) and.b p0.x, hr48.z, hr11.z
1434[00000200_00000000] (rpt2)nop
1435[06820000_00000000] predt
1436[46f000de_2010100c] shr.b r55.z, c3.x, 16
1437[465000df_100c00c8] mull.u r55.w, r50.x, c3.x
1438[46f000c0_201000c8] shr.b r48.x, r50.x, 16
1439[465000de_00de00c8] mull.u r55.z, r50.x, r55.z
1440[465000c0_00c0100c] mull.u r48.x, c3.x, r48.x
1441[46d000de_201000de] shl.b r55.z, r55.z, 16
1442[46d000c0_201000c0] shl.b r48.x, r48.x, 16
1443[421000de_00df00de] add.u r55.z, r55.z, r55.w
1444[421000c0_00de00c0] add.u r48.x, r48.x, r55.z
1445[421000c0_200100c0] add.u r48.x, r48.x, 1
1446[46d0003f_20020000] shl.b r15.w, r0.x, 2
1447[202cc040_00000006] mov.u32u32 r16.x, c1.z
1448[202cc041_00000007] mov.u32u32 r16.y, c1.w
1449[00000000_00000000] nop
1450[4218183f_003f00c0] (ss)(nop3) add.u r15.w, r48.x, r15.w
1451[00000200_00000000] (rpt2)nop
1452[c0d6813f_0180001a] stg.a.u32 g[r16.x+(r15.w<<2)], r3.y, 1
1453[07820000_00000000] prede
1454[00000600_00000000] (rpt6)nop
1455[438808f8_002f00c2] (nop3) and.b p0.x, hr48.z, hr11.w
1456[00000200_00000000] (rpt2)nop
1457[06820000_00000000] predt
1458[46f000c2_2010100c] shr.b r48.z, c3.x, 16
1459[465000c3_100c00c8] mull.u r48.w, r50.x, c3.x
1460[46f000c4_201000c8] shr.b r49.x, r50.x, 16
1461[465000c2_00c200c8] mull.u r48.z, r50.x, r48.z
1462[465000c4_00c4100c] mull.u r49.x, c3.x, r49.x
1463[46d000c2_201000c2] shl.b r48.z, r48.z, 16
1464[46d000c4_201000c4] shl.b r49.x, r49.x, 16
1465[421000c2_00c300c2] add.u r48.z, r48.z, r48.w
1466[421000c4_00c200c4] add.u r49.x, r49.x, r48.z
1467[421000c4_200200c4] add.u r49.x, r49.x, 2
1468[46d00042_20020000] shl.b r16.z, r0.x, 2
1469[202cc043_00000006] mov.u32u32 r16.w, c1.z
1470[202cc044_00000007] mov.u32u32 r17.x, c1.w
1471[00000000_00000000] nop
1472[42181842_004200c4] (ss)(nop3) add.u r16.z, r49.x, r16.z
1473[00000200_00000000] (rpt2)nop
1474[c0d68742_01800012] stg.a.u32 g[r16.w+(r16.z<<2)], r2.y, 1
1475[07820000_00000000] prede
1476[00000600_00000000] (rpt6)nop
1477[42a500f9_200000c2] cmps.s.ne p0.y, hr48.z, h(0)
1478[429808fa_100a0019] (nop3) cmps.u.lt p0.z, r6.y, c2.z
1479[00000200_00000000] (rpt2)nop
1480[00b0a020_00000012] brao !p0.y, !p0.z, #l1498
1481[46f000c5_2010100c] shr.b r49.y, c3.x, 16
1482[465000c6_100c00c8] mull.u r49.z, r50.x, c3.x
1483[465000c5_00c500c8] mull.u r49.y, r50.x, r49.y
1484[46d000c5_201000c5] shl.b r49.y, r49.y, 16
1485[46f000c8_201000c8] shr.b r50.x, r50.x, 16
1486[421000c5_00c600c5] add.u r49.y, r49.y, r49.z
1487[465000c8_00c8100c] mull.u r50.x, c3.x, r50.x
1488[46d000c8_201000c8] shl.b r50.x, r50.x, 16
1489[421000c8_00c500c8] add.u r50.x, r50.x, r49.y
1490[421000c8_200300c8] add.u r50.x, r50.x, 3
1491[46d00000_20020000] shl.b r0.x, r0.x, 2
1492[202cc045_00000006] mov.u32u32 r17.y, c1.z
1493[202cc046_00000007] mov.u32u32 r17.z, c1.w
1494[00000000_00000000] nop
1495[42181800_000000c8] (ss)(nop3) add.u r0.x, r50.x, r0.x
1496[00000200_00000000] (rpt2)nop
1497[c0d68b00_0180000a] stg.a.u32 g[r17.y+(r0.x<<2)], r1.y, 1
1498[0b000000_00000000] l1498:
1498[0b000000_00000000] (jp)end
1499[00000000_00000000] nop
1500[00000000_00000000] nop
1501[00000000_00000000] nop
1502[00000000_00000000] nop
1503[00000000_00000000] nop
