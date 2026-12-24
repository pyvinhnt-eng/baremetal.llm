  0[03820000_00000008] shps #l8
  1[02820000_00000007] getone #l8
  2[421000c3_27ff1009] add.u r48.w, c2.y, -1
  3[46f000c4_20021007] shr.b r49.x, c1.w, 2
  4[00001000_00000000] (ss)nop
  5[c7060010_01800186] stc.u32 c[16], r48.w, 1
  6[c7060011_01800188] stc.u32 c[17], r49.x, 1
  7[14021000_00000000] (sy)(ss)shpe
  8[4ed000c0_200600c0] l8:
  8[4ed000c0_200600c0] (jp)shl.b r48.x, r48.x, 6
  9[46d000c1_200200c1] shl.b r48.y, r48.y, 2
 10[429340ca_100900c1] cmps.u.ge hr50.z, r48.y, c2.y
 11[20244003_00000006] mov.f32f32 r0.w, c1.z
 12[42101000_000000c0] (ss)add.u r0.x, r48.x, r0.x
 13[42ad00fa_200000ca] (nop2) cmps.s.ne p0.z, hr50.z, h(0)
 14[46d80804_20020000] (nop3) shl.b r1.x, r0.x, 2
 15[429b08f9_10080004] (nop3) cmps.u.ge p0.y, r1.x, c2.x
 16[00000200_00000000] (rpt2)nop
 17[00c04020_000005d0] brao p0.z, p0.y, #l1505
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
 40[429340da_100600cc] l40:
 40[429340da_100600cc] cmps.u.ge hr54.z, r51.x, c1.z
 41[42ad18f9_200000da] (ss)(nop3) cmps.s.ne p0.y, hr54.z, h(0)
 42[00000200_00000000] (rpt2)nop
 43[00a00000_00000454] br p0.y, #l1151
 44[46f000ce_20101006] shr.b r51.z, c1.z, 16
 45[465000cf_100600c1] mull.u r51.w, r48.y, c1.z
 46[46f000d0_201000c1] shr.b r52.x, r48.y, 16
 47[465000ce_00ce00c1] mull.u r51.z, r48.y, r51.z
 48[465000d0_00d01006] mull.u r52.x, c1.z, r52.x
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
 59[46f002d2_20101006] (rpt2)shr.b r52.z, c1.z, 16
 60[46580ad5_00d200c9] (rpt2)mull.u r53.y, (r)r50.y, (r)r52.z
 61[46d00ad8_201000d5] (rpt2)shl.b r54.x, (r)r53.y, 16
 62[202cc016_00000002] mov.u32u32 r5.z, c0.z
 63[202cc017_00000003] mov.u32u32 r5.w, c0.w
 64[46500015_10060000] mull.u r5.y, r0.x, c1.z
 65[202cc018_00000000] mov.u32u32 r6.x, c0.x
 66[61818015_00150000] madsh.m16 r5.y, r0.x, r0.w, r5.y
 67[202cc019_00000001] mov.u32u32 r6.y, c0.y
 68[4210101b_204100d1] (ss)add.u r6.w, r52.y, 65
 69[4210001c_204500d1] add.u r7.x, r52.y, 69
 70[200cc01d_000000d1] mov.u32u32 r7.y, r52.y
 71[421000d1_200100d1] add.u r52.y, r52.y, 1
 72[61800015_00151006] madsh.m16 r5.y, c1.z, r0.x, r5.y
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
134[465000d2_00ce1006] mull.u r52.z, c1.z, r51.z
135[471000d5_201000d5] ashr.b r53.y, r53.y, 16
136[421000cd_00d300cd] add.u r51.y, r51.y, r52.w
137[465000db_100600c9] mull.u r54.w, r50.y, c1.z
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
152[465009dc_100600ca] (rpt1)mull.u r55.x, (r)r50.z, c1.z
153[465801d3_00cf1006] (rpt1)mull.u r52.w, c1.z, (r)r51.w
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
358[421000d8_200c00c0] add.u r54.x, r48.x, 12
359[421009d3_00d800db] (rpt1)add.u r52.w, (r)r54.w, r54.x
360[202cc064_00000002] mov.u32u32 r25.x, c0.z
361[202cc065_00000003] mov.u32u32 r25.y, c0.w
362[204cc06f_00000000] mov.u32u32 r27.w, 0
363[204cc066_03030303] mov.u32u32 r25.z, 0x3030303
364[204cc069_00000000] mov.u32u32 r26.y, 0
365[204cc075_00000000] mov.u32u32 r29.y, 0
366[200cd07a_000000c3] (ss)mov.u32u32 r30.z, r48.w
367[421000c3_00d600d1] add.u r48.w, r52.y, r53.z
368[200cc07b_000000c4] mov.u32u32 r30.w, r49.x
369[421000c4_00d700d1] add.u r49.x, r52.y, r53.w
370[200cc07c_000000c5] mov.u32u32 r31.x, r49.y
371[421000c5_00d800d1] add.u r49.y, r52.y, r54.x
372[200cc07d_000000ce] mov.u32u32 r31.y, r51.z
373[421000ce_00d600db] add.u r51.z, r54.w, r53.z
374[421000d6_00d600df] add.u r53.z, r55.w, r53.z
375[42100067_00de001a] add.u r25.w, r6.z, r55.z
376[421000de_200100de] add.u r55.z, r55.z, 1
377[204cc07f_00000000] mov.u32u32 r31.w, 0
378[200cc021_000000cf] mov.u32u32 r8.y, r51.w
379[c006001b_04d900f5] ldg.a.u32 r6.w, g[r25.x+(r30.z<<2)], 4
380[421000cf_00d700dc] add.u r51.w, r55.x, r53.w
381[421000d7_00d700df] add.u r53.w, r55.w, r53.w
382[421000df_00d800df] add.u r55.w, r55.w, r54.x
383[200cc024_000000d0] mov.u32u32 r9.x, r52.x
384[c006002c_04d900f7] ldg.a.u32 r11.x, g[r25.x+(r30.w<<2)], 4
385[46d00068_20020067] shl.b r26.x, r25.w, 2
386[c0060030_04d900f9] ldg.a.u32 r12.x, g[r25.x+(r31.x<<2)], 4
387[200cc029_000000d3] mov.u32u32 r10.y, r52.w
388[c0060034_04d900fb] ldg.a.u32 r13.x, g[r25.x+(r31.y<<2)], 4
389[200cd01f_000000c3] (ss)mov.u32u32 r7.w, r48.w
390[200cc020_000000ce] mov.u32u32 r8.x, r51.z
391[4210006e_20010068] add.u r27.z, r26.x, 1
392[42100074_20020068] add.u r29.x, r26.x, 2
393[4210007e_20030068] add.u r31.z, r26.x, 3
394[a0003f6a_000000d1] isam.1d (u32)(xyzw)r26.z, r26.x, s#0, t#0
395[200cc022_000000d6] mov.u32u32 r8.z, r53.z
396[200cc023_000000c4] mov.u32u32 r8.w, r49.x
397[200cc025_000000cf] mov.u32u32 r9.y, r51.w
398[200cc027_000000d7] mov.u32u32 r9.w, r53.w
399[a0003f70_000000dd] isam.1d (u32)(xyzw)r28.x, r27.z, s#0, t#0
400[200cc028_000000c5] mov.u32u32 r10.x, r49.y
401[a0003f76_000000e9] isam.1d (u32)(xyzw)r29.z, r29.x, s#0, t#0
402[200cc02a_000000d4] mov.u32u32 r10.z, r53.x
403[a0003f15_000000fd] isam.1d (u32)(xyzw)r5.y, r31.z, s#0, t#0
404[200cc02b_000000df] mov.u32u32 r10.w, r55.w
405[429300f9_200400de] cmps.u.ge p0.y, r55.z, 4
406[300cc001_0000002c] (sy)mov.u32u32 r0.y, r11.x
407[43900042_10200070] and.b r16.z, r28.x, c8.x
408[64380446_00663002] shrm r17.z, 2, r28.x, r25.z
409[200cc002_0000001b] mov.u32u32 r0.z, r6.w
410[43900039_1020006a] and.b r14.y, r26.z, c8.x
411[66a1005e_005e6001] dp2acc.mixed.low r23.z, r0.y, r16.z, r23.z
412[200cc001_00000030] mov.u32u32 r0.y, r12.x
413[66a10062_0062601b] dp2acc.mixed.low r24.z, r6.w, r16.z, r24.z
414[669c8063_00636002] dp2acc.mixed.low r24.w, r0.z, r14.y, r24.w
415[669c805f_005f602c] dp2acc.mixed.low r23.w, r11.x, r14.y, r23.w
416[66a1005a_005a6001] dp2acc.mixed.low r22.z, r0.y, r16.z, r22.z
417[200cc001_00000034] mov.u32u32 r0.y, r13.x
418[66a10062_4062601b] dp2acc.mixed.high r24.z, r6.w, r16.z, r24.z
419[200cc002_0000001b] mov.u32u32 r0.z, r6.w
420[6435043d_00663002] shrm r15.y, 2, r26.z, r25.z
421[66a10056_00566001] dp2acc.mixed.low r21.z, r0.y, r16.z, r21.z
422[200cc001_0000002c] mov.u32u32 r0.y, r11.x
423[669c805b_005b6030] dp2acc.mixed.low r22.w, r12.x, r14.y, r22.w
424[669c805f_405f602c] dp2acc.mixed.high r23.w, r11.x, r14.y, r23.w
425[669c8063_40636002] dp2acc.mixed.high r24.w, r0.z, r14.y, r24.w
426[66a1005e_405e6001] dp2acc.mixed.high r23.z, r0.y, r16.z, r23.z
427[200cc001_00000030] mov.u32u32 r0.y, r12.x
428[200cc002_0000002d] mov.u32u32 r0.z, r11.y
429[669c8057_00576034] dp2acc.mixed.low r21.w, r13.x, r14.y, r21.w
430[66a3005e_005e602d] dp2acc.mixed.low r23.z, r11.y, r17.z, r23.z
431[66a1005a_405a6001] dp2acc.mixed.high r22.z, r0.y, r16.z, r22.z
432[200cc001_00000034] mov.u32u32 r0.y, r13.x
433[669c805b_405b6030] dp2acc.mixed.high r22.w, r12.x, r14.y, r22.w
434[66a3005e_405e602d] dp2acc.mixed.high r23.z, r11.y, r17.z, r23.z
435[66a3005a_005a6031] dp2acc.mixed.low r22.z, r12.y, r17.z, r22.z
436[66a10042_40566001] dp2acc.mixed.high r16.z, r0.y, r16.z, r21.z
437[200cc001_0000001c] mov.u32u32 r0.y, r7.x
438[669e805f_005f6002] dp2acc.mixed.low r23.w, r0.z, r15.y, r23.w
439[66a3005a_405a6031] dp2acc.mixed.high r22.z, r12.y, r17.z, r22.z
440[66a30042_00426035] dp2acc.mixed.low r16.z, r13.y, r17.z, r16.z
441[66a30062_00626001] dp2acc.mixed.low r24.z, r0.y, r17.z, r24.z
442[200cc001_0000001c] mov.u32u32 r0.y, r7.x
443[200cc002_00000031] mov.u32u32 r0.z, r12.y
444[669c8039_40576034] dp2acc.mixed.high r14.y, r13.x, r14.y, r21.w
445[669e8063_0063601c] dp2acc.mixed.low r24.w, r7.x, r15.y, r24.w
446[66a30062_40626001] dp2acc.mixed.high r24.z, r0.y, r17.z, r24.z
447[66a30046_40426035] dp2acc.mixed.high r17.z, r13.y, r17.z, r16.z
448[c0060042_04d9003f] ldg.a.u32 r16.z, g[r25.x+(r7.w<<2)], 4
449[669e805b_005b6002] dp2acc.mixed.low r22.w, r0.z, r15.y, r22.w
450[200cc002_00000035] mov.u32u32 r0.z, r13.y
451[6435043e_00663004] shrm r15.z, 4, r26.z, r25.z
452[4390007a_10200076] and.b r30.z, r29.z, c8.x
453[669e8063_4063601c] dp2acc.mixed.high r24.w, r7.x, r15.y, r24.w
454[669e8039_00396002] dp2acc.mixed.low r14.y, r0.z, r15.y, r14.y
455[200cc002_0000002d] mov.u32u32 r0.z, r11.y
456[66bd0061_0061601b] dp2acc.mixed.low r24.y, r6.w, r30.z, r24.y
457[66bd005d_005d602c] dp2acc.mixed.low r23.y, r11.x, r30.z, r23.y
458[66bd0059_00596030] dp2acc.mixed.low r22.y, r12.x, r30.z, r22.y
459[669e805f_405f6002] dp2acc.mixed.high r23.w, r0.z, r15.y, r23.w
460[200cc002_00000031] mov.u32u32 r0.z, r12.y
461[66bd0055_00556034] dp2acc.mixed.low r21.y, r13.x, r30.z, r21.y
462[669f0063_0063601d] dp2acc.mixed.low r24.w, r7.y, r15.z, r24.w
463[669f005f_005f602e] dp2acc.mixed.low r23.w, r11.z, r15.z, r23.w
464[669e805b_405b6002] dp2acc.mixed.high r22.w, r0.z, r15.y, r22.w
465[200cc002_00000035] mov.u32u32 r0.z, r13.y
466[643b047e_00663002] shrm r31.z, 2, r29.z, r25.z
467[6435046a_00663006] shrm r26.z, 6, r26.z, r25.z
468[669f005b_005b6032] dp2acc.mixed.low r22.w, r12.z, r15.z, r22.w
469[669e803d_40396002] dp2acc.mixed.high r15.y, r0.z, r15.y, r14.y
470[43900039_10200015] and.b r14.y, r5.y, c8.x
471[66bd0061_4061601b] dp2acc.mixed.high r24.y, r6.w, r30.z, r24.y
472[66bd005d_405d602c] dp2acc.mixed.high r23.y, r11.x, r30.z, r23.y
473[669f003d_003d6036] dp2acc.mixed.low r15.y, r13.z, r15.z, r15.y
474[669c8060_0060601b] dp2acc.mixed.low r24.x, r6.w, r14.y, r24.x
475[669c805c_005c602c] dp2acc.mixed.low r23.x, r11.x, r14.y, r23.x
476[669c8058_00586030] dp2acc.mixed.low r22.x, r12.x, r14.y, r22.x
477[669c8054_00546034] dp2acc.mixed.low r21.x, r13.x, r14.y, r21.x
478[66bd0059_40596030] dp2acc.mixed.high r22.y, r12.x, r30.z, r22.y
479[669f0063_4063601d] dp2acc.mixed.high r24.w, r7.y, r15.z, r24.w
480[669f005f_405f602e] dp2acc.mixed.high r23.w, r11.z, r15.z, r23.w
481[669f005b_405b6032] dp2acc.mixed.high r22.w, r12.z, r15.z, r22.w
482[669c801b_4060601b] dp2acc.mixed.high r6.w, r6.w, r14.y, r24.x
483[669c802c_405c602c] dp2acc.mixed.high r11.x, r11.x, r14.y, r23.x
484[669c8030_40586030] dp2acc.mixed.high r12.x, r12.x, r14.y, r22.x
485[66bd007a_40556034] dp2acc.mixed.high r30.z, r13.x, r30.z, r21.y
486[669f003e_403d6036] dp2acc.mixed.high r15.z, r13.z, r15.z, r15.y
487[669c8034_40546034] dp2acc.mixed.high r13.x, r13.x, r14.y, r21.x
488[640a843d_00663002] shrm r15.y, 2, r5.y, r25.z
489[66bf0061_0061601c] dp2acc.mixed.low r24.y, r7.x, r31.z, r24.y
490[66bf005d_005d602d] dp2acc.mixed.low r23.y, r11.y, r31.z, r23.y
491[66bf0059_00596031] dp2acc.mixed.low r22.y, r12.y, r31.z, r22.y
492[66b50063_0063601e] dp2acc.mixed.low r24.w, r7.z, r26.z, r24.w
493[66b5005f_005f602f] dp2acc.mixed.low r23.w, r11.w, r26.z, r23.w
494[66b5005b_005b6033] dp2acc.mixed.low r22.w, r12.w, r26.z, r22.w
495[66bf007a_007a6035] dp2acc.mixed.low r30.z, r13.y, r31.z, r30.z
496[66b5003e_003e6037] dp2acc.mixed.low r15.z, r13.w, r26.z, r15.z
497[669e801b_001b601c] dp2acc.mixed.low r6.w, r7.x, r15.y, r6.w
498[669e802c_002c602d] dp2acc.mixed.low r11.x, r11.y, r15.y, r11.x
499[669e8030_00306031] dp2acc.mixed.low r12.x, r12.y, r15.y, r12.x
500[669e8034_00346035] dp2acc.mixed.low r13.x, r13.y, r15.y, r13.x
501[64380447_00663004] shrm r17.w, 4, r28.x, r25.z
502[643b047f_00663004] shrm r31.w, 4, r29.z, r25.z
503[200cc002_0000001d] mov.u32u32 r0.z, r7.y
504[66bf0061_4061601c] dp2acc.mixed.high r24.y, r7.x, r31.z, r24.y
505[66bf005d_405d602d] dp2acc.mixed.high r23.y, r11.y, r31.z, r23.y
506[66bf0059_40596031] dp2acc.mixed.high r22.y, r12.y, r31.z, r22.y
507[66b50063_4063601e] dp2acc.mixed.high r24.w, r7.z, r26.z, r24.w
508[66b5005f_405f602f] dp2acc.mixed.high r23.w, r11.w, r26.z, r23.w
509[66b5005b_405b6033] dp2acc.mixed.high r22.w, r12.w, r26.z, r22.w
510[669e801c_401b601c] dp2acc.mixed.high r7.x, r7.x, r15.y, r6.w
511[669e802d_402c602d] dp2acc.mixed.high r11.y, r11.y, r15.y, r11.x
512[669e8031_40306031] dp2acc.mixed.high r12.y, r12.y, r15.y, r12.x
513[66bf007e_407a6035] dp2acc.mixed.high r31.z, r13.y, r31.z, r30.z
514[66b5006a_403e6037] dp2acc.mixed.high r26.z, r13.w, r26.z, r15.z
515[669e8035_40346035] dp2acc.mixed.high r13.y, r13.y, r15.y, r13.x
516[640a843e_00663004] shrm r15.z, 4, r5.y, r25.z
517[66a38062_0062601d] dp2acc.mixed.low r24.z, r7.y, r17.w, r24.z
518[66a3805e_005e602e] dp2acc.mixed.low r23.z, r11.z, r17.w, r23.z
519[66a3805a_005a6032] dp2acc.mixed.low r22.z, r12.z, r17.w, r22.z
520[66a38046_00466036] dp2acc.mixed.low r17.z, r13.z, r17.w, r17.z
521[66bf8061_00616002] dp2acc.mixed.low r24.y, r0.z, r31.w, r24.y
522[66bf805d_005d602e] dp2acc.mixed.low r23.y, r11.z, r31.w, r23.y
523[66bf8059_00596032] dp2acc.mixed.low r22.y, r12.z, r31.w, r22.y
524[66bf807e_007e6036] dp2acc.mixed.low r31.z, r13.z, r31.w, r31.z
525[669f001c_001c601d] dp2acc.mixed.low r7.x, r7.y, r15.z, r7.x
526[669f002d_002d602e] dp2acc.mixed.low r11.y, r11.z, r15.z, r11.y
527[669f0031_00316032] dp2acc.mixed.low r12.y, r12.z, r15.z, r12.y
528[669f0035_00356036] dp2acc.mixed.low r13.y, r13.z, r15.z, r13.y
529[200cc002_0000001d] mov.u32u32 r0.z, r7.y
530[200cc001_0000001e] mov.u32u32 r0.y, r7.z
531[64380470_00663006] shrm r28.x, 6, r28.x, r25.z
532[643b0476_00663006] shrm r29.z, 6, r29.z, r25.z
533[640a8415_00663006] shrm r5.y, 6, r5.y, r25.z
534[66a38062_4062601d] dp2acc.mixed.high r24.z, r7.y, r17.w, r24.z
535[66a3805e_405e602e] dp2acc.mixed.high r23.z, r11.z, r17.w, r23.z
536[66a3805a_405a6032] dp2acc.mixed.high r22.z, r12.z, r17.w, r22.z
537[66bf805d_405d602e] dp2acc.mixed.high r23.y, r11.z, r31.w, r23.y
538[66bf8059_40596032] dp2acc.mixed.high r22.y, r12.z, r31.w, r22.y
539[66bf8061_40616002] dp2acc.mixed.high r24.y, r0.z, r31.w, r24.y
540[669f001d_401c601d] dp2acc.mixed.high r7.y, r7.y, r15.z, r7.x
541[66a38047_40466036] dp2acc.mixed.high r17.w, r13.z, r17.w, r17.z
542[669f002e_402d602e] dp2acc.mixed.high r11.z, r11.z, r15.z, r11.y
543[669f0032_40316032] dp2acc.mixed.high r12.z, r12.z, r15.z, r12.y
544[66bf807f_407e6036] dp2acc.mixed.high r31.w, r13.z, r31.w, r31.z
545[669f0036_40356036] dp2acc.mixed.high r13.z, r13.z, r15.z, r13.y
546[66b80062_00626001] dp2acc.mixed.low r24.z, r0.y, r28.x, r24.z
547[66b8005e_005e602f] dp2acc.mixed.low r23.z, r11.w, r28.x, r23.z
548[66b8005a_005a6033] dp2acc.mixed.low r22.z, r12.w, r28.x, r22.z
549[66bb005d_005d602f] dp2acc.mixed.low r23.y, r11.w, r29.z, r23.y
550[66bb0059_00596033] dp2acc.mixed.low r22.y, r12.w, r29.z, r22.y
551[66bb0061_0061601e] dp2acc.mixed.low r24.y, r7.z, r29.z, r24.y
552[668a801d_001d601e] dp2acc.mixed.low r7.y, r7.z, r5.y, r7.y
553[66b80047_00476037] dp2acc.mixed.low r17.w, r13.w, r28.x, r17.w
554[668a802e_002e602f] dp2acc.mixed.low r11.z, r11.w, r5.y, r11.z
555[668a8032_00326033] dp2acc.mixed.low r12.z, r12.w, r5.y, r12.z
556[66bb007f_007f6037] dp2acc.mixed.low r31.w, r13.w, r29.z, r31.w
557[668a8036_00366037] dp2acc.mixed.low r13.z, r13.w, r5.y, r13.z
558[200cc001_0000001e] mov.u32u32 r0.y, r7.z
559[4390093a_1020006b] (rpt1)and.b r14.z, (r)r26.w, c8.x
560[64360419_00663004] shrm r6.y, 4, r27.x, r25.z
561[4390003c_1020006d] and.b r15.x, r27.y, c8.x
562[43900053_10200071] and.b r20.w, r28.y, c8.x
563[4390097b_10200077] (rpt1)and.b r30.w, (r)r29.w, c8.x
564[4390007d_10200016] and.b r31.y, r5.z, c8.x
565[64388456_00663002] shrm r21.z, 2, r28.y, r25.z
566[64388457_00663004] shrm r21.w, 4, r28.y, r25.z
567[643c141f_00663004] (ss)shrm r7.w, 4, r30.x, r25.z
568[643b845c_00663004] shrm r23.x, 4, r29.w, r25.z
569[643b8458_00663002] shrm r22.x, 2, r29.w, r25.z
570[43900055_10200073] and.b r21.y, r28.w, c8.x
571[640c0439_00663002] shrm r14.y, 2, r6.x, r25.z
572[43900054_10200072] and.b r21.x, r28.z, c8.x
573[6439041b_00663002] shrm r6.w, 2, r28.z, r25.z
574[640b842c_00663002] shrm r11.x, 2, r5.w, r25.z
575[64368430_00663004] shrm r12.x, 4, r27.y, r25.z
576[640c043d_00663004] shrm r15.y, 4, r6.x, r25.z
577[43900034_10200079] and.b r13.x, r30.y, c8.x
578[640b0402_00663004] shrm r0.z, 4, r5.z, r25.z
579[6439041c_00663004] shrm r7.x, 4, r28.z, r25.z
580[64358446_00663002] shrm r17.z, 2, r26.w, r25.z
581[640b842d_00663004] shrm r11.y, 4, r5.w, r25.z
582[64398431_00663002] shrm r12.y, 2, r28.w, r25.z
583[4390007e_10200017] and.b r31.z, r5.w, c8.x
584[643c8435_00663002] shrm r13.y, 2, r30.y, r25.z
585[66b8005e_405e602f] dp2acc.mixed.high r23.z, r11.w, r28.x, r23.z
586[66b8005a_405a6033] dp2acc.mixed.high r22.z, r12.w, r28.x, r22.z
587[66bb005d_405d602f] dp2acc.mixed.high r23.y, r11.w, r29.z, r23.y
588[66bb0059_40596033] dp2acc.mixed.high r22.y, r12.w, r29.z, r22.y
589[66bb0061_4061601e] dp2acc.mixed.high r24.y, r7.z, r29.z, r24.y
590[66b80062_40626001] dp2acc.mixed.high r24.z, r0.y, r28.x, r24.z
591[64388471_00663006] shrm r28.y, 6, r28.y, r25.z
592[643b8477_00663006] shrm r29.w, 6, r29.w, r25.z
593[64390472_00663006] shrm r28.z, 6, r28.z, r25.z
594[640b8417_00663006] shrm r5.w, 6, r5.w, r25.z
595[668a802f_402e602f] dp2acc.mixed.high r11.w, r11.w, r5.y, r11.z
596[668a8033_40326033] dp2acc.mixed.high r12.w, r12.w, r5.y, r12.z
597[668a801e_401d601e] dp2acc.mixed.high r7.z, r7.z, r5.y, r7.y
598[66bb0076_407f6037] dp2acc.mixed.high r29.z, r13.w, r29.z, r31.w
599[640b0401_00663002] shrm r0.y, 2, r5.z, r25.z
600[66b80070_40476037] dp2acc.mixed.high r28.x, r13.w, r28.x, r17.w
601[6436842e_00663002] shrm r11.z, 2, r27.y, r25.z
602[64398432_00663004] shrm r12.z, 4, r28.w, r25.z
603[643c041d_00663002] shrm r7.y, 2, r30.x, r25.z
604[4390007f_10200018] and.b r31.w, r6.x, c8.x
605[640b0416_00663006] shrm r5.z, 6, r5.z, r25.z
606[668a8037_40366037] dp2acc.mixed.high r13.w, r13.w, r5.y, r13.z
607[64358447_00663004] shrm r17.w, 4, r26.w, r25.z
608[6436846d_00663006] shrm r27.y, 6, r27.y, r25.z
609[64398473_00663006] shrm r28.w, 6, r28.w, r25.z
610[643c0478_00663006] shrm r30.x, 6, r30.x, r25.z
611[640c0418_00663006] shrm r6.x, 6, r6.x, r25.z
612[64360415_00663002] shrm r5.y, 2, r27.x, r25.z
613[643c8436_00663004] shrm r13.z, 4, r30.y, r25.z
614[6435846b_00663006] shrm r26.w, 6, r26.w, r25.z
615[6436046c_00663006] shrm r27.x, 6, r27.x, r25.z
616[643c8479_00663006] shrm r30.y, 6, r30.y, r25.z
617[c0060066_04d90041] ldg.a.u32 r25.z, g[r25.x+(r8.x<<2)], 4
618[769d0063_00636042] (sy)dp2acc.mixed.low r24.w, r16.z, r14.z, r24.w
619[66bd8061_00616042] dp2acc.mixed.low r24.y, r16.z, r30.w, r24.y
620[66a98062_00626042] dp2acc.mixed.low r24.z, r16.z, r20.w, r24.z
621[66be801e_001e6042] dp2acc.mixed.low r7.z, r16.z, r31.y, r7.z
622[669d0063_40636042] dp2acc.mixed.high r24.w, r16.z, r14.z, r24.w
623[66bd8061_40616042] dp2acc.mixed.high r24.y, r16.z, r30.w, r24.y
624[669d005f_005f6066] dp2acc.mixed.low r23.w, r25.z, r14.z, r23.w
625[66bd805d_005d6066] dp2acc.mixed.low r23.y, r25.z, r30.w, r23.y
626[66a30063_00636043] dp2acc.mixed.low r24.w, r16.w, r17.z, r24.w
627[66ac0061_00616043] dp2acc.mixed.low r24.y, r16.w, r22.x, r24.y
628[66a98062_40626042] dp2acc.mixed.high r24.z, r16.z, r20.w, r24.z
629[669d005f_405f6066] dp2acc.mixed.high r23.w, r25.z, r14.z, r23.w
630[66a30063_40636043] dp2acc.mixed.high r24.w, r16.w, r17.z, r24.w
631[66ac0061_40616043] dp2acc.mixed.high r24.y, r16.w, r22.x, r24.y
632[66be8042_401e6042] dp2acc.mixed.high r16.z, r16.z, r31.y, r7.z
633[200cc01e_00000045] mov.u32u32 r7.z, r17.y
634[66a38063_00636044] dp2acc.mixed.low r24.w, r17.x, r17.w, r24.w
635[66ae0061_00616044] dp2acc.mixed.low r24.y, r17.x, r23.x, r24.y
636[66bd805d_405d6066] dp2acc.mixed.high r23.y, r25.z, r30.w, r23.y
637[66a3005f_005f6067] dp2acc.mixed.low r23.w, r25.w, r17.z, r23.w
638[66a38063_40636044] dp2acc.mixed.high r24.w, r17.x, r17.w, r24.w
639[66ae0061_40616044] dp2acc.mixed.high r24.y, r17.x, r23.x, r24.y
640[66ac005d_005d6067] dp2acc.mixed.low r23.y, r25.w, r22.x, r23.y
641[66a3005f_405f6067] dp2acc.mixed.high r23.w, r25.w, r17.z, r23.w
642[66b58063_0063601e] dp2acc.mixed.low r24.w, r7.z, r26.w, r24.w
643[200cc01e_00000045] mov.u32u32 r7.z, r17.y
644[66ac005d_405d6067] dp2acc.mixed.high r23.y, r25.w, r22.x, r23.y
645[66a3805f_005f6068] dp2acc.mixed.low r23.w, r26.x, r17.w, r23.w
646[66a9805e_005e6066] dp2acc.mixed.low r23.z, r25.z, r20.w, r23.z
647[66bb8061_0061601e] dp2acc.mixed.low r24.y, r7.z, r29.w, r24.y
648[200cc01e_00000045] mov.u32u32 r7.z, r17.y
649[66ae005d_005d6068] dp2acc.mixed.low r23.y, r26.x, r23.x, r23.y
650[66a3805f_405f6068] dp2acc.mixed.high r23.w, r26.x, r17.w, r23.w
651[66be802f_002f6066] dp2acc.mixed.low r11.w, r25.z, r31.y, r11.w
652[66b58063_4063601e] dp2acc.mixed.high r24.w, r7.z, r26.w, r24.w
653[200cc01e_00000045] mov.u32u32 r7.z, r17.y
654[66ae005d_405d6068] dp2acc.mixed.high r23.y, r26.x, r23.x, r23.y
655[66a9805e_405e6066] dp2acc.mixed.high r23.z, r25.z, r20.w, r23.z
656[66be8066_402f6066] dp2acc.mixed.high r25.z, r25.z, r31.y, r11.w
657[66bb8061_4061601e] dp2acc.mixed.high r24.y, r7.z, r29.w, r24.y
658[200cc01e_00000069] mov.u32u32 r7.z, r26.y
659[200cc02f_0000001f] mov.u32u32 r11.w, r7.w
660[66ab0062_00626043] dp2acc.mixed.low r24.z, r16.w, r21.z, r24.z
661[66808042_00426043] dp2acc.mixed.low r16.z, r16.w, r0.y, r16.z
662[66b5805f_005f601e] dp2acc.mixed.low r23.w, r7.z, r26.w, r23.w
663[200cc01e_00000069] mov.u32u32 r7.z, r26.y
664[66ab0062_40626043] dp2acc.mixed.high r24.z, r16.w, r21.z, r24.z
665[66808043_40426043] dp2acc.mixed.high r16.w, r16.w, r0.y, r16.z
666[66ab005e_005e6067] dp2acc.mixed.low r23.z, r25.w, r21.z, r23.z
667[66bb805d_005d601e] dp2acc.mixed.low r23.y, r7.z, r29.w, r23.y
668[200cc01e_00000069] mov.u32u32 r7.z, r26.y
669[66ab8062_00626044] dp2acc.mixed.low r24.z, r17.x, r21.w, r24.z
670[66810043_00436044] dp2acc.mixed.low r16.w, r17.x, r0.z, r16.w
671[66808066_00666067] dp2acc.mixed.low r25.z, r25.w, r0.y, r25.z
672[66b5805f_405f601e] dp2acc.mixed.high r23.w, r7.z, r26.w, r23.w
673[200cc01e_00000069] mov.u32u32 r7.z, r26.y
674[66ab8062_40626044] dp2acc.mixed.high r24.z, r17.x, r21.w, r24.z
675[66810044_40436044] dp2acc.mixed.high r17.x, r17.x, r0.z, r16.w
676[66ab005e_405e6067] dp2acc.mixed.high r23.z, r25.w, r21.z, r23.z
677[66bb805d_405d601e] dp2acc.mixed.high r23.y, r7.z, r29.w, r23.y
678[c006001e_04d90043] ldg.a.u32 r7.z, g[r25.x+(r8.y<<2)], 4
679[66b88062_00626045] dp2acc.mixed.low r24.z, r17.y, r28.y, r24.z
680[668b0044_00446045] dp2acc.mixed.low r17.x, r17.y, r5.z, r17.x
681[66808067_40666067] dp2acc.mixed.high r25.w, r25.w, r0.y, r25.z
682[66ab805e_005e6068] dp2acc.mixed.low r23.z, r26.x, r21.w, r23.z
683[66b88062_40626045] dp2acc.mixed.high r24.z, r17.y, r28.y, r24.z
684[668b0045_40446045] dp2acc.mixed.high r17.y, r17.y, r5.z, r17.x
685[66810067_00676068] dp2acc.mixed.low r25.w, r26.x, r0.z, r25.w
686[66ab805e_405ee068] (nop2) dp2acc.mixed.high r23.z, r26.x, r21.w, r23.z
687[66810068_40676068] dp2acc.mixed.high r26.x, r26.x, r0.z, r25.w
688[66b8805e_005ee069] (nop2) dp2acc.mixed.low r23.z, r26.y, r28.y, r23.z
689[668b0068_00686069] dp2acc.mixed.low r26.x, r26.y, r5.z, r26.x
690[66b8805e_405ee069] (nop2) dp2acc.mixed.high r23.z, r26.y, r28.y, r23.z
691[668b0069_40686069] dp2acc.mixed.high r26.y, r26.y, r5.z, r26.x
692[769d005b_005b601e] (sy)dp2acc.mixed.low r22.w, r7.z, r14.z, r22.w
693[66bd8059_0059601e] dp2acc.mixed.low r22.y, r7.z, r30.w, r22.y
694[66a9805a_005a601e] dp2acc.mixed.low r22.z, r7.z, r20.w, r22.z
695[66be8033_0033601e] dp2acc.mixed.low r12.w, r7.z, r31.y, r12.w
696[669d005b_405b601e] dp2acc.mixed.high r22.w, r7.z, r14.z, r22.w
697[66bd8059_4059601e] dp2acc.mixed.high r22.y, r7.z, r30.w, r22.y
698[66a9805a_405a601e] dp2acc.mixed.high r22.z, r7.z, r20.w, r22.z
699[66be801e_4033601e] dp2acc.mixed.high r7.z, r7.z, r31.y, r12.w
700[66a3005b_005b601f] dp2acc.mixed.low r22.w, r7.w, r17.z, r22.w
701[66ac0059_0059601f] dp2acc.mixed.low r22.y, r7.w, r22.x, r22.y
702[66ab005a_005a601f] dp2acc.mixed.low r22.z, r7.w, r21.z, r22.z
703[6680801e_001e601f] dp2acc.mixed.low r7.z, r7.w, r0.y, r7.z
704[66a3005b_405b601f] dp2acc.mixed.high r22.w, r7.w, r17.z, r22.w
705[66ac0059_4059601f] dp2acc.mixed.high r22.y, r7.w, r22.x, r22.y
706[66ab005a_405a601f] dp2acc.mixed.high r22.z, r7.w, r21.z, r22.z
707[6680801f_401e601f] dp2acc.mixed.high r7.w, r7.w, r0.y, r7.z
708[66a3805b_005b6020] dp2acc.mixed.low r22.w, r8.x, r17.w, r22.w
709[66ae0059_00596020] dp2acc.mixed.low r22.y, r8.x, r23.x, r22.y
710[200cc01e_00000021] mov.u32u32 r7.z, r8.y
711[66ab805a_005a6020] dp2acc.mixed.low r22.z, r8.x, r21.w, r22.z
712[66a3805b_405b6020] dp2acc.mixed.high r22.w, r8.x, r17.w, r22.w
713[6681001f_001f6020] dp2acc.mixed.low r7.w, r8.x, r0.z, r7.w
714[66ae0059_40596020] dp2acc.mixed.high r22.y, r8.x, r23.x, r22.y
715[66ab805a_405a6020] dp2acc.mixed.high r22.z, r8.x, r21.w, r22.z
716[66b5805b_005b601e] dp2acc.mixed.low r22.w, r7.z, r26.w, r22.w
717[200cc01e_00000021] mov.u32u32 r7.z, r8.y
718[66810020_401f6020] dp2acc.mixed.high r8.x, r8.x, r0.z, r7.w
719[66b8805a_005a6021] dp2acc.mixed.low r22.z, r8.y, r28.y, r22.z
720[200cc033_0000001d] mov.u32u32 r12.w, r7.y
721[66bb8059_0059601e] dp2acc.mixed.low r22.y, r7.z, r29.w, r22.y
722[200cc01e_00000021] mov.u32u32 r7.z, r8.y
723[668b0020_00206021] dp2acc.mixed.low r8.x, r8.y, r5.z, r8.x
724[66b8885a_405a6021] (nop1) dp2acc.mixed.high r22.z, r8.y, r28.y, r22.z
725[66b5805b_405b601e] dp2acc.mixed.high r22.w, r7.z, r26.w, r22.w
726[200cc01e_00000021] mov.u32u32 r7.z, r8.y
727[668b0021_4020e021] (nop2) dp2acc.mixed.high r8.y, r8.y, r5.z, r8.x
728[66bb8059_4059601e] dp2acc.mixed.high r22.y, r7.z, r29.w, r22.y
729[c006001d_04d90045] ldg.a.u32 r7.y, g[r25.x+(r8.z<<2)], 4
730[300cc022_0000001d] (sy)mov.u32u32 r8.z, r7.y
731[669d006a_006a601d] dp2acc.mixed.low r26.z, r7.y, r14.z, r26.z
732[66a98070_0070601d] dp2acc.mixed.low r28.x, r7.y, r20.w, r28.x
733[66bd8076_0076601d] dp2acc.mixed.low r29.z, r7.y, r30.w, r29.z
734[66be8037_00376022] dp2acc.mixed.low r13.w, r8.z, r31.y, r13.w
735[200cc022_0000001d] mov.u32u32 r8.z, r7.y
736[669d003a_406a601d] dp2acc.mixed.high r14.z, r7.y, r14.z, r26.z
737[66a98053_4070601d] dp2acc.mixed.high r20.w, r7.y, r20.w, r28.x
738[66bd807b_4076601d] dp2acc.mixed.high r30.w, r7.y, r30.w, r29.z
739[66be801d_40376022] dp2acc.mixed.high r7.y, r8.z, r31.y, r13.w
740[200cc037_0000001e] mov.u32u32 r13.w, r7.z
741[66ab0053_0053601e] dp2acc.mixed.low r20.w, r7.z, r21.z, r20.w
742[66ac007b_007b601e] dp2acc.mixed.low r30.w, r7.z, r22.x, r30.w
743[6680801d_001d601e] dp2acc.mixed.low r7.y, r7.z, r0.y, r7.y
744[66a3003a_003a6037] dp2acc.mixed.low r14.z, r13.w, r17.z, r14.z
745[200cc037_0000001e] mov.u32u32 r13.w, r7.z
746[66ab0056_4053601e] dp2acc.mixed.high r21.z, r7.z, r21.z, r20.w
747[66ac0058_407b601e] dp2acc.mixed.high r22.x, r7.z, r22.x, r30.w
748[6680801e_401d601e] dp2acc.mixed.high r7.z, r7.z, r0.y, r7.y
749[66a30046_403a6037] dp2acc.mixed.high r17.z, r13.w, r17.z, r14.z
750[66ab8056_0056601f] dp2acc.mixed.low r21.z, r7.w, r21.w, r21.z
751[66ae0058_0058601f] dp2acc.mixed.low r22.x, r7.w, r23.x, r22.x
752[6681001e_001e601f] dp2acc.mixed.low r7.z, r7.w, r0.z, r7.z
753[66a38046_0046601f] dp2acc.mixed.low r17.z, r7.w, r17.w, r17.z
754[66ab8057_4056601f] dp2acc.mixed.high r21.w, r7.w, r21.w, r21.z
755[66ae085c_4058601f] (nop1) dp2acc.mixed.high r23.x, r7.w, r23.x, r22.x
756[66a38047_4046601f] dp2acc.mixed.high r17.w, r7.w, r17.w, r17.z
757[66b88057_00576020] dp2acc.mixed.low r21.w, r8.x, r28.y, r21.w
758[6681001f_401e601f] dp2acc.mixed.high r7.w, r7.w, r0.z, r7.z
759[66bb805c_005c6020] dp2acc.mixed.low r23.x, r8.x, r29.w, r23.x
760[66b58047_00476020] dp2acc.mixed.low r17.w, r8.x, r26.w, r17.w
761[66b88071_40576020] dp2acc.mixed.high r28.y, r8.x, r28.y, r21.w
762[668b001f_001f6020] dp2acc.mixed.low r7.w, r8.x, r5.z, r7.w
763[66bb8077_405c6020] dp2acc.mixed.high r29.w, r8.x, r29.w, r23.x
764[66b5806b_40476020] dp2acc.mixed.high r26.w, r8.x, r26.w, r17.w
765[c0060046_04d90047] ldg.a.u32 r17.z, g[r25.x+(r8.w<<2)], 4
766[00000000_00000000] nop
767[668b0020_401f6020] dp2acc.mixed.high r8.x, r8.x, r5.z, r7.w
768[769d8063_00636046] (sy)dp2acc.mixed.low r24.w, r17.z, r14.w, r24.w
769[200cc001_00000046] mov.u32u32 r0.y, r17.z
770[66be0061_00616046] dp2acc.mixed.low r24.y, r17.z, r31.x, r24.y
771[66bf0045_00456046] dp2acc.mixed.low r17.y, r17.z, r31.z, r17.y
772[669d8063_40636046] dp2acc.mixed.high r24.w, r17.z, r14.w, r24.w
773[66aa0062_00626001] dp2acc.mixed.low r24.z, r0.y, r21.x, r24.z
774[66be0061_40616046] dp2acc.mixed.high r24.y, r17.z, r31.x, r24.y
775[200cc001_00000046] mov.u32u32 r0.y, r17.z
776[66bf0046_40456046] dp2acc.mixed.high r17.z, r17.z, r31.z, r17.y
777[c0060042_04d90049] ldg.a.u32 r16.z, g[r25.x+(r9.x<<2)], 4
778[200cc002_00000047] mov.u32u32 r0.z, r17.w
779[00000000_00000000] nop
780[66aa0062_40626001] dp2acc.mixed.high r24.z, r0.y, r21.x, r24.z
781[200cc001_00000048] mov.u32u32 r0.y, r18.x
782[668a8063_00636002] dp2acc.mixed.low r24.w, r0.z, r5.y, r24.w
783[200cc002_00000047] mov.u32u32 r0.z, r17.w
784[668d8062_00626047] dp2acc.mixed.low r24.z, r17.w, r6.w, r24.z
785[66960846_00466047] (nop1) dp2acc.mixed.low r17.z, r17.w, r11.x, r17.z
786[66998061_00616002] dp2acc.mixed.low r24.y, r0.z, r12.w, r24.y
787[668d8062_40626047] dp2acc.mixed.high r24.z, r17.w, r6.w, r24.z
788[200cc002_00000047] mov.u32u32 r0.z, r17.w
789[00000100_00000000] (rpt1)nop
790[668e0062_00626001] dp2acc.mixed.low r24.z, r0.y, r7.x, r24.z
791[200cc001_00000048] mov.u32u32 r0.y, r18.x
792[668a8063_40636002] dp2acc.mixed.high r24.w, r0.z, r5.y, r24.w
793[200cc002_00000047] mov.u32u32 r0.z, r17.w
794[66960047_40466047] dp2acc.mixed.high r17.w, r17.w, r11.x, r17.z
795[668e0062_40626001] dp2acc.mixed.high r24.z, r0.y, r7.x, r24.z
796[668c8063_00636048] dp2acc.mixed.low r24.w, r18.x, r6.y, r24.w
797[66998061_40616002] dp2acc.mixed.high r24.y, r0.z, r12.w, r24.y
798[66968047_00476048] dp2acc.mixed.low r17.w, r18.x, r11.y, r17.w
799[66b90062_00626049] dp2acc.mixed.low r24.z, r18.y, r28.z, r24.z
800[668c8063_40636048] dp2acc.mixed.high r24.w, r18.x, r6.y, r24.w
801[66978861_00616048] (nop1) dp2acc.mixed.low r24.y, r18.x, r11.w, r24.y
802[66b90062_40626049] dp2acc.mixed.high r24.z, r18.y, r28.z, r24.z
803[66b60063_00636049] dp2acc.mixed.low r24.w, r18.y, r27.x, r24.w
804[66978061_40616048] dp2acc.mixed.high r24.y, r18.x, r11.w, r24.y
805[66968848_40476048] (nop1) dp2acc.mixed.high r18.x, r18.x, r11.y, r17.w
806[66b60063_40636049] dp2acc.mixed.high r24.w, r18.y, r27.x, r24.w
807[66bc0061_00616049] dp2acc.mixed.low r24.y, r18.y, r30.x, r24.y
808[668b8048_0048e049] (nop2) dp2acc.mixed.low r18.x, r18.y, r5.w, r18.x
809[66bc0061_40616049] dp2acc.mixed.high r24.y, r18.y, r30.x, r24.y
810[668b8049_40486049] dp2acc.mixed.high r18.y, r18.y, r5.w, r18.x
811[769d805f_005f6042] (sy)dp2acc.mixed.low r23.w, r16.z, r14.w, r23.w
812[66be005d_005d6042] dp2acc.mixed.low r23.y, r16.z, r31.x, r23.y
813[66bf0069_00696042] dp2acc.mixed.low r26.y, r16.z, r31.z, r26.y
814[200cc001_00000042] mov.u32u32 r0.y, r16.z
815[669d805f_405f6042] dp2acc.mixed.high r23.w, r16.z, r14.w, r23.w
816[66be005d_405d6042] dp2acc.mixed.high r23.y, r16.z, r31.x, r23.y
817[200cc002_00000043] mov.u32u32 r0.z, r16.w
818[66aa005e_005e6001] dp2acc.mixed.low r23.z, r0.y, r21.x, r23.z
819[200cc001_00000042] mov.u32u32 r0.y, r16.z
820[66bf0042_40696042] dp2acc.mixed.high r16.z, r16.z, r31.z, r26.y
821[c0060066_04d9004b] ldg.a.u32 r25.z, g[r25.x+(r9.y<<2)], 4
822[668a805f_005f6002] dp2acc.mixed.low r23.w, r0.z, r5.y, r23.w
823[200cc002_00000043] mov.u32u32 r0.z, r16.w
824[66aa005e_405e6001] dp2acc.mixed.high r23.z, r0.y, r21.x, r23.z
825[200cc001_00000044] mov.u32u32 r0.y, r17.x
826[66960042_00426043] dp2acc.mixed.low r16.z, r16.w, r11.x, r16.z
827[6699805d_005d6002] dp2acc.mixed.low r23.y, r0.z, r12.w, r23.y
828[668d805e_005e6043] dp2acc.mixed.low r23.z, r16.w, r6.w, r23.z
829[200cc002_00000043] mov.u32u32 r0.z, r16.w
830[00000100_00000000] (rpt1)nop
831[668d805e_405e6043] dp2acc.mixed.high r23.z, r16.w, r6.w, r23.z
832[668a805f_405f6002] dp2acc.mixed.high r23.w, r0.z, r5.y, r23.w
833[200cc002_00000043] mov.u32u32 r0.z, r16.w
834[66960043_40426043] dp2acc.mixed.high r16.w, r16.w, r11.x, r16.z
835[668e005e_005e6001] dp2acc.mixed.low r23.z, r0.y, r7.x, r23.z
836[200cc001_00000044] mov.u32u32 r0.y, r17.x
837[6699805d_405d6002] dp2acc.mixed.high r23.y, r0.z, r12.w, r23.y
838[668c805f_005f6044] dp2acc.mixed.low r23.w, r17.x, r6.y, r23.w
839[66968043_00436044] dp2acc.mixed.low r16.w, r17.x, r11.y, r16.w
840[668e005e_405e6001] dp2acc.mixed.high r23.z, r0.y, r7.x, r23.z
841[6697805d_005d6044] dp2acc.mixed.low r23.y, r17.x, r11.w, r23.y
842[668c885f_405f6044] (nop1) dp2acc.mixed.high r23.w, r17.x, r6.y, r23.w
843[66b9005e_005e6045] dp2acc.mixed.low r23.z, r17.y, r28.z, r23.z
844[6697805d_405d6044] dp2acc.mixed.high r23.y, r17.x, r11.w, r23.y
845[66b6005f_005f6045] dp2acc.mixed.low r23.w, r17.y, r27.x, r23.w
846[66968044_40436044] dp2acc.mixed.high r17.x, r17.x, r11.y, r16.w
847[66b9005e_405e6045] dp2acc.mixed.high r23.z, r17.y, r28.z, r23.z
848[66bc005d_005d6045] dp2acc.mixed.low r23.y, r17.y, r30.x, r23.y
849[66b6005f_405f6045] dp2acc.mixed.high r23.w, r17.y, r27.x, r23.w
850[668b8844_00446045] (nop1) dp2acc.mixed.low r17.x, r17.y, r5.w, r17.x
851[66bc085d_405d6045] (nop1) dp2acc.mixed.high r23.y, r17.y, r30.x, r23.y
852[668b8045_40446045] dp2acc.mixed.high r17.y, r17.y, r5.w, r17.x
853[769d805b_005b6066] (sy)dp2acc.mixed.low r22.w, r25.z, r14.w, r22.w
854[66be0059_00596066] dp2acc.mixed.low r22.y, r25.z, r31.x, r22.y
855[66bf0021_00216066] dp2acc.mixed.low r8.y, r25.z, r31.z, r8.y
856[200cc001_00000066] mov.u32u32 r0.y, r25.z
857[669d805b_405b6066] dp2acc.mixed.high r22.w, r25.z, r14.w, r22.w
858[66be0059_40596066] dp2acc.mixed.high r22.y, r25.z, r31.x, r22.y
859[200cc002_00000067] mov.u32u32 r0.z, r25.w
860[66aa005a_005a6001] dp2acc.mixed.low r22.z, r0.y, r21.x, r22.z
861[200cc001_00000066] mov.u32u32 r0.y, r25.z
862[66bf0066_40216066] dp2acc.mixed.high r25.z, r25.z, r31.z, r8.y
863[c0060021_04d9004f] ldg.a.u32 r8.y, g[r25.x+(r9.w<<2)], 4
864[668a805b_005b6002] dp2acc.mixed.low r22.w, r0.z, r5.y, r22.w
865[200cc002_00000067] mov.u32u32 r0.z, r25.w
866[66aa005a_405a6001] dp2acc.mixed.high r22.z, r0.y, r21.x, r22.z
867[200cc001_00000068] mov.u32u32 r0.y, r26.x
868[66960066_00666067] dp2acc.mixed.low r25.z, r25.w, r11.x, r25.z
869[66998059_00596002] dp2acc.mixed.low r22.y, r0.z, r12.w, r22.y
870[200cc002_00000067] mov.u32u32 r0.z, r25.w
871[668d805a_005ae067] (nop2) dp2acc.mixed.low r22.z, r25.w, r6.w, r22.z
872[668a805b_405b6002] dp2acc.mixed.high r22.w, r0.z, r5.y, r22.w
873[200cc002_00000067] mov.u32u32 r0.z, r25.w
874[668d805a_405a6067] dp2acc.mixed.high r22.z, r25.w, r6.w, r22.z
875[66960067_40666067] dp2acc.mixed.high r25.w, r25.w, r11.x, r25.z
876[668c805b_005b6068] dp2acc.mixed.low r22.w, r26.x, r6.y, r22.w
877[66998059_40596002] dp2acc.mixed.high r22.y, r0.z, r12.w, r22.y
878[668e005a_005a6001] dp2acc.mixed.low r22.z, r0.y, r7.x, r22.z
879[200cc001_00000068] mov.u32u32 r0.y, r26.x
880[668c805b_405b6068] dp2acc.mixed.high r22.w, r26.x, r6.y, r22.w
881[66978059_00596068] dp2acc.mixed.low r22.y, r26.x, r11.w, r22.y
882[66968067_00676068] dp2acc.mixed.low r25.w, r26.x, r11.y, r25.w
883[668e005a_405a6001] dp2acc.mixed.high r22.z, r0.y, r7.x, r22.z
884[66b6005b_005b6069] dp2acc.mixed.low r22.w, r26.y, r27.x, r22.w
885[66978059_40596068] dp2acc.mixed.high r22.y, r26.x, r11.w, r22.y
886[66968068_40676068] dp2acc.mixed.high r26.x, r26.x, r11.y, r25.w
887[66b9005a_005a6069] dp2acc.mixed.low r22.z, r26.y, r28.z, r22.z
888[66b6005b_405b6069] dp2acc.mixed.high r22.w, r26.y, r27.x, r22.w
889[66bc0059_00596069] dp2acc.mixed.low r22.y, r26.y, r30.x, r22.y
890[668b8068_00686069] dp2acc.mixed.low r26.x, r26.y, r5.w, r26.x
891[66b9085a_405a6069] (nop1) dp2acc.mixed.high r22.z, r26.y, r28.z, r22.z
892[66bc0059_40596069] dp2acc.mixed.high r22.y, r26.y, r30.x, r22.y
893[668b8069_40686069] dp2acc.mixed.high r26.y, r26.y, r5.w, r26.x
894[76aa0071_00716021] (sy)dp2acc.mixed.low r28.y, r8.y, r21.x, r28.y
895[66be0077_00776021] dp2acc.mixed.low r29.w, r8.y, r31.x, r29.w
896[200cc001_00000024] mov.u32u32 r0.y, r9.x
897[200cc002_00000021] mov.u32u32 r0.z, r8.y
898[66aa0054_40716021] dp2acc.mixed.high r21.x, r8.y, r21.x, r28.y
899[c006006e_04d90051] ldg.a.u32 r27.z, g[r25.x+(r10.x<<2)], 4
900[66be007c_40776021] dp2acc.mixed.high r31.x, r8.y, r31.x, r29.w
901[c0060074_04d90053] ldg.a.u32 r29.x, g[r25.x+(r10.y<<2)], 4
902[66bf0020_00206021] dp2acc.mixed.low r8.x, r8.y, r31.z, r8.x
903[669d806b_006b6002] dp2acc.mixed.low r26.w, r0.z, r14.w, r26.w
904[668d8054_00546022] dp2acc.mixed.low r21.x, r8.z, r6.w, r21.x
905[6699807c_007c6022] dp2acc.mixed.low r31.x, r8.z, r12.w, r31.x
906[200cc002_00000021] mov.u32u32 r0.z, r8.y
907[66bf0021_40206021] dp2acc.mixed.high r8.y, r8.y, r31.z, r8.x
908[668d801b_40546022] dp2acc.mixed.high r6.w, r8.z, r6.w, r21.x
909[66998033_407c6022] dp2acc.mixed.high r12.w, r8.z, r12.w, r31.x
910[c006007a_04d90055] ldg.a.u32 r30.z, g[r25.x+(r10.z<<2)], 4
911[669d803b_406b6002] dp2acc.mixed.high r14.w, r0.z, r14.w, r26.w
912[200cc002_00000023] mov.u32u32 r0.z, r8.w
913[668e001b_001b6023] dp2acc.mixed.low r6.w, r8.w, r7.x, r6.w
914[66960021_00216022] dp2acc.mixed.low r8.y, r8.z, r11.x, r8.y
915[668a883b_003b6022] (nop1) dp2acc.mixed.low r14.w, r8.z, r5.y, r14.w
916[668e081c_401b6023] (nop1) dp2acc.mixed.high r7.x, r8.w, r7.x, r6.w
917[668a8015_403b6022] dp2acc.mixed.high r5.y, r8.z, r5.y, r14.w
918[66960022_40216022] dp2acc.mixed.high r8.z, r8.z, r11.x, r8.y
919[66b9001c_001c6001] dp2acc.mixed.low r7.x, r0.y, r28.z, r7.x
920[200cc001_00000024] mov.u32u32 r0.y, r9.x
921[668c8015_00156002] dp2acc.mixed.low r5.y, r0.z, r6.y, r5.y
922[200cc002_00000023] mov.u32u32 r0.z, r8.w
923[66968022_00226023] dp2acc.mixed.low r8.z, r8.w, r11.y, r8.z
924[66b90072_401c6001] dp2acc.mixed.high r28.z, r0.y, r28.z, r7.x
925[c006001b_04d90057] ldg.a.u32 r6.w, g[r25.x+(r10.w<<2)], 4
926[00000000_00000000] nop
927[668c8019_40156002] dp2acc.mixed.high r6.y, r0.z, r6.y, r5.y
928[200cc002_00000023] mov.u32u32 r0.z, r8.w
929[00000100_00000000] (rpt1)nop
930[66b60019_00196024] dp2acc.mixed.low r6.y, r9.x, r27.x, r6.y
931[66978033_00336002] dp2acc.mixed.low r12.w, r0.z, r11.w, r12.w
932[200cc002_00000023] mov.u32u32 r0.z, r8.w
933[66968023_40226023] dp2acc.mixed.high r8.w, r8.w, r11.y, r8.z
934[66b6086c_40196024] (nop1) dp2acc.mixed.high r27.x, r9.x, r27.x, r6.y
935[6697802f_40336002] dp2acc.mixed.high r11.w, r0.z, r11.w, r12.w
936[668b8023_0023e024] (nop2) dp2acc.mixed.low r8.w, r9.x, r5.w, r8.w
937[66bc082f_002fe024] (nop3) dp2acc.mixed.low r11.w, r9.x, r30.x, r11.w
938[66bc0078_402f6024] dp2acc.mixed.high r30.x, r9.x, r30.x, r11.w
939[668b8024_40236024] dp2acc.mixed.high r9.x, r9.x, r5.w, r8.w
940[769e0063_0063606e] (sy)dp2acc.mixed.low r24.w, r27.z, r15.x, r24.w
941[669a0061_0061606e] dp2acc.mixed.low r24.y, r27.z, r13.x, r24.y
942[200cc002_0000006f] mov.u32u32 r0.z, r27.w
943[669e005f_005f6074] dp2acc.mixed.low r23.w, r29.x, r15.x, r23.w
944[669e0063_4063606e] dp2acc.mixed.high r24.w, r27.z, r15.x, r24.w
945[669a0061_4061606e] dp2acc.mixed.high r24.y, r27.z, r13.x, r24.y
946[66aa8062_0062606e] dp2acc.mixed.low r24.z, r27.z, r21.y, r24.z
947[669a005d_005d6074] dp2acc.mixed.low r23.y, r29.x, r13.x, r23.y
948[66970063_0063606f] dp2acc.mixed.low r24.w, r27.w, r11.z, r24.w
949[669a8061_00616002] dp2acc.mixed.low r24.y, r0.z, r13.y, r24.y
950[200cc002_0000006f] mov.u32u32 r0.z, r27.w
951[669e005f_405f6074] dp2acc.mixed.high r23.w, r29.x, r15.x, r23.w
952[66970063_4063606f] dp2acc.mixed.high r24.w, r27.w, r11.z, r24.w
953[66aa8062_4062606e] dp2acc.mixed.high r24.z, r27.z, r21.y, r24.z
954[669a8061_40616002] dp2acc.mixed.high r24.y, r0.z, r13.y, r24.y
955[200cc002_00000071] mov.u32u32 r0.z, r28.y
956[66980063_00636070] dp2acc.mixed.low r24.w, r28.x, r12.x, r24.w
957[669a005d_405d6074] dp2acc.mixed.high r23.y, r29.x, r13.x, r23.y
958[669b0061_00616070] dp2acc.mixed.low r24.y, r28.x, r13.z, r24.y
959[6697005f_005f6075] dp2acc.mixed.low r23.w, r29.y, r11.z, r23.w
960[66980063_40636070] dp2acc.mixed.high r24.w, r28.x, r12.x, r24.w
961[66aa805e_005e6074] dp2acc.mixed.low r23.z, r29.x, r21.y, r23.z
962[669b0061_40616070] dp2acc.mixed.high r24.y, r28.x, r13.z, r24.y
963[66988062_0062606f] dp2acc.mixed.low r24.z, r27.w, r12.y, r24.z
964[66b68063_00636002] dp2acc.mixed.low r24.w, r0.z, r27.y, r24.w
965[200cc002_00000071] mov.u32u32 r0.z, r28.y
966[6697005f_405f6075] dp2acc.mixed.high r23.w, r29.y, r11.z, r23.w
967[200cc001_00000070] mov.u32u32 r0.y, r28.x
968[66aa805e_405e6074] dp2acc.mixed.high r23.z, r29.x, r21.y, r23.z
969[66bc8061_00616002] dp2acc.mixed.low r24.y, r0.z, r30.y, r24.y
970[200cc002_00000071] mov.u32u32 r0.z, r28.y
971[66988062_4062606f] dp2acc.mixed.high r24.z, r27.w, r12.y, r24.z
972[6698005f_005f6076] dp2acc.mixed.low r23.w, r29.z, r12.x, r23.w
973[66aa805a_005a607a] dp2acc.mixed.low r22.z, r30.z, r21.y, r22.z
974[66b68063_40636002] dp2acc.mixed.high r24.w, r0.z, r27.y, r24.w
975[200cc002_00000071] mov.u32u32 r0.z, r28.y
976[6698805e_005e6075] dp2acc.mixed.low r23.z, r29.y, r12.y, r23.z
977[66990062_00626001] dp2acc.mixed.low r24.z, r0.y, r12.z, r24.z
978[6698005f_405f6076] dp2acc.mixed.high r23.w, r29.z, r12.x, r23.w
979[66bc8061_40616002] dp2acc.mixed.high r24.y, r0.z, r30.y, r24.y
980[200cc002_00000075] mov.u32u32 r0.z, r29.y
981[200cc001_00000070] mov.u32u32 r0.y, r28.x
982[66aa805a_405a607a] dp2acc.mixed.high r22.z, r30.z, r21.y, r22.z
983[6698805e_405e6075] dp2acc.mixed.high r23.z, r29.y, r12.y, r23.z
984[669a805d_005d6002] dp2acc.mixed.low r23.y, r0.z, r13.y, r23.y
985[200cc002_00000075] mov.u32u32 r0.z, r29.y
986[66990062_40626001] dp2acc.mixed.high r24.z, r0.y, r12.z, r24.z
987[200cc001_00000076] mov.u32u32 r0.y, r29.z
988[669e005b_005b607a] dp2acc.mixed.low r22.w, r30.z, r15.x, r22.w
989[669a805d_405d6002] dp2acc.mixed.high r23.y, r0.z, r13.y, r23.y
990[200cc002_00000077] mov.u32u32 r0.z, r29.w
991[6698805a_005a607b] dp2acc.mixed.low r22.z, r30.w, r12.y, r22.z
992[6699005e_005e6001] dp2acc.mixed.low r23.z, r0.y, r12.z, r23.z
993[669b005d_005d6076] dp2acc.mixed.low r23.y, r29.z, r13.z, r23.y
994[66b6805f_005f6002] dp2acc.mixed.low r23.w, r0.z, r27.y, r23.w
995[200cc002_00000077] mov.u32u32 r0.z, r29.w
996[200cc001_00000076] mov.u32u32 r0.y, r29.z
997[669b005d_405d6076] dp2acc.mixed.high r23.y, r29.z, r13.z, r23.y
998[669a0059_0059607a] dp2acc.mixed.low r22.y, r30.z, r13.x, r22.y
999[669e005b_405b607a] dp2acc.mixed.high r22.w, r30.z, r15.x, r22.w
1000[6698805a_405a607b] dp2acc.mixed.high r22.z, r30.w, r12.y, r22.z
1001[66bc805d_005d6002] dp2acc.mixed.low r23.y, r0.z, r30.y, r23.y
1002[200cc002_00000077] mov.u32u32 r0.z, r29.w
1003[6699005e_405e6001] dp2acc.mixed.high r23.z, r0.y, r12.z, r23.z
1004[200cc001_0000007c] mov.u32u32 r0.y, r31.x
1005[66bf8049_0049606e] dp2acc.mixed.low r18.y, r27.z, r31.w, r18.y
1006[66b6805f_405f6002] dp2acc.mixed.high r23.w, r0.z, r27.y, r23.w
1007[200cc002_00000077] mov.u32u32 r0.z, r29.w
1008[66bf8045_00456074] dp2acc.mixed.low r17.y, r29.x, r31.w, r17.y
1009[66bf8069_0069607a] dp2acc.mixed.low r26.y, r30.z, r31.w, r26.y
1010[66aa8072_0072601b] dp2acc.mixed.low r28.z, r6.w, r21.y, r28.z
1011[669e006c_006c601b] dp2acc.mixed.low r27.x, r6.w, r15.x, r27.x
1012[669a0078_0078601b] dp2acc.mixed.low r30.x, r6.w, r13.x, r30.x
1013[66bf8024_0024601b] dp2acc.mixed.low r9.x, r6.w, r31.w, r9.x
1014[669a0059_4059607a] dp2acc.mixed.high r22.y, r30.z, r13.x, r22.y
1015[6697005b_005b607b] dp2acc.mixed.low r22.w, r30.w, r11.z, r22.w
1016[6699005a_005a6001] dp2acc.mixed.low r22.z, r0.y, r12.z, r22.z
1017[66bc805d_405d6002] dp2acc.mixed.high r23.y, r0.z, r30.y, r23.y
1018[200cc001_0000007c] mov.u32u32 r0.y, r31.x
1019[200cc002_0000007b] mov.u32u32 r0.z, r30.w
1020[66bf806e_4049606e] dp2acc.mixed.high r27.z, r27.z, r31.w, r18.y
1021[66bf8074_40456074] dp2acc.mixed.high r29.x, r29.x, r31.w, r17.y
1022[66aa8055_4072601b] dp2acc.mixed.high r21.y, r6.w, r21.y, r28.z
1023[669e003c_406c601b] dp2acc.mixed.high r15.x, r6.w, r15.x, r27.x
1024[66bf807a_4069607a] dp2acc.mixed.high r30.z, r30.z, r31.w, r26.y
1025[669a0034_4078601b] dp2acc.mixed.high r13.x, r6.w, r13.x, r30.x
1026[6697005b_405b607b] dp2acc.mixed.high r22.w, r30.w, r11.z, r22.w
1027[6699005a_405a6001] dp2acc.mixed.high r22.z, r0.y, r12.z, r22.z
1028[669a8059_00596002] dp2acc.mixed.low r22.y, r0.z, r13.y, r22.y
1029[66bf801b_4024601b] dp2acc.mixed.high r6.w, r6.w, r31.w, r9.x
1030[200cc001_0000001c] mov.u32u32 r0.y, r7.x
1031[200cc002_0000007b] mov.u32u32 r0.z, r30.w
1032[669c806e_006e606f] dp2acc.mixed.low r27.z, r27.w, r14.y, r27.z
1033[669c8074_00746075] dp2acc.mixed.low r29.x, r29.y, r14.y, r29.x
1034[66988055_0055601c] dp2acc.mixed.low r21.y, r7.x, r12.y, r21.y
1035[669c807a_007a607b] dp2acc.mixed.low r30.z, r30.w, r14.y, r30.z
1036[669a8034_0034601c] dp2acc.mixed.low r13.x, r7.x, r13.y, r13.x
1037[6698005b_005b607c] dp2acc.mixed.low r22.w, r31.x, r12.x, r22.w
1038[669c801b_001b601c] dp2acc.mixed.low r6.w, r7.x, r14.y, r6.w
1039[6697003c_003c6001] dp2acc.mixed.low r15.x, r0.y, r11.z, r15.x
1040[669a8059_40596002] dp2acc.mixed.high r22.y, r0.z, r13.y, r22.y
1041[200cc001_0000001c] mov.u32u32 r0.y, r7.x
1042[669c806f_406e606f] dp2acc.mixed.high r27.w, r27.w, r14.y, r27.z
1043[669c8075_40746075] dp2acc.mixed.high r29.y, r29.y, r14.y, r29.x
1044[66988031_4055601c] dp2acc.mixed.high r12.y, r7.x, r12.y, r21.y
1045[669c807b_407a607b] dp2acc.mixed.high r30.w, r30.w, r14.y, r30.z
1046[6698005b_405b607c] dp2acc.mixed.high r22.w, r31.x, r12.x, r22.w
1047[669b0059_0059607c] dp2acc.mixed.low r22.y, r31.x, r13.z, r22.y
1048[200cc002_0000007d] mov.u32u32 r0.z, r31.y
1049[669a8035_4034601c] dp2acc.mixed.high r13.y, r7.x, r13.y, r13.x
1050[6697002e_403c6001] dp2acc.mixed.high r11.z, r0.y, r11.z, r15.x
1051[669c801c_401b601c] dp2acc.mixed.high r7.x, r7.x, r14.y, r6.w
1052[669e806f_006f6070] dp2acc.mixed.low r27.w, r28.x, r15.y, r27.w
1053[669e8075_00756076] dp2acc.mixed.low r29.y, r29.z, r15.y, r29.y
1054[66990031_0031601d] dp2acc.mixed.low r12.y, r7.y, r12.z, r12.y
1055[669e807b_007b607c] dp2acc.mixed.low r30.w, r31.x, r15.y, r30.w
1056[669b0059_4059607c] dp2acc.mixed.high r22.y, r31.x, r13.z, r22.y
1057[66b6805b_005b6002] dp2acc.mixed.low r22.w, r0.z, r27.y, r22.w
1058[669b0035_0035601d] dp2acc.mixed.low r13.y, r7.y, r13.z, r13.y
1059[6698002e_002e601d] dp2acc.mixed.low r11.z, r7.y, r12.x, r11.z
1060[669e801c_001c601d] dp2acc.mixed.low r7.x, r7.y, r15.y, r7.x
1061[200cc002_0000007d] mov.u32u32 r0.z, r31.y
1062[669e8070_406f6070] dp2acc.mixed.high r28.x, r28.x, r15.y, r27.w
1063[669e8076_40756076] dp2acc.mixed.high r29.z, r29.z, r15.y, r29.y
1064[66990032_4031601d] dp2acc.mixed.high r12.z, r7.y, r12.z, r12.y
1065[669e807c_407b607c] dp2acc.mixed.high r31.x, r31.x, r15.y, r30.w
1066[669b0036_4035601d] dp2acc.mixed.high r13.z, r7.y, r13.z, r13.y
1067[66980030_402e601d] dp2acc.mixed.high r12.x, r7.y, r12.x, r11.z
1068[66bc8059_00596002] dp2acc.mixed.low r22.y, r0.z, r30.y, r22.y
1069[669e801d_401c601d] dp2acc.mixed.high r7.y, r7.y, r15.y, r7.x
1070[200cc002_0000007d] mov.u32u32 r0.z, r31.y
1071[66b98062_00626071] dp2acc.mixed.low r24.z, r28.y, r28.w, r24.z
1072[66b9805e_005e6077] dp2acc.mixed.low r23.z, r29.w, r28.w, r23.z
1073[66b9805a_005a607d] dp2acc.mixed.low r22.z, r31.y, r28.w, r22.z
1074[668c0070_00706071] dp2acc.mixed.low r28.x, r28.y, r6.x, r28.x
1075[668c0076_00766077] dp2acc.mixed.low r29.z, r29.w, r6.x, r29.z
1076[66b98032_0032601e] dp2acc.mixed.low r12.z, r7.z, r28.w, r12.z
1077[668c007c_007c607d] dp2acc.mixed.low r31.x, r31.y, r6.x, r31.x
1078[66bc8036_0036601e] dp2acc.mixed.low r13.z, r7.z, r30.y, r13.z
1079[66b68030_0030601e] dp2acc.mixed.low r12.x, r7.z, r27.y, r12.x
1080[668c001d_001d601e] dp2acc.mixed.low r7.y, r7.z, r6.x, r7.y
1081[66b6805b_405b6002] dp2acc.mixed.high r22.w, r0.z, r27.y, r22.w
1082[200cc002_0000007d] mov.u32u32 r0.z, r31.y
1083[66b98062_40626071] dp2acc.mixed.high r24.z, r28.y, r28.w, r24.z
1084[66b9805e_405e6077] dp2acc.mixed.high r23.z, r29.w, r28.w, r23.z
1085[66b9805a_405a607d] dp2acc.mixed.high r22.z, r31.y, r28.w, r22.z
1086[668c0060_40706071] dp2acc.mixed.high r24.x, r28.y, r6.x, r28.x
1087[668c005c_40766077] dp2acc.mixed.high r23.x, r29.w, r6.x, r29.z
1088[66b98056_4032601e] dp2acc.mixed.high r21.z, r7.z, r28.w, r12.z
1089[668c0058_407c607d] dp2acc.mixed.high r22.x, r31.y, r6.x, r31.x
1090[66bc8055_4036601e] dp2acc.mixed.high r21.y, r7.z, r30.y, r13.z
1091[66b68057_4030601e] dp2acc.mixed.high r21.w, r7.z, r27.y, r12.x
1092[668c0054_401d601e] dp2acc.mixed.high r21.x, r7.z, r6.x, r7.y
1093[66bc8059_40596002] dp2acc.mixed.high r22.y, r0.z, r30.y, r22.y
1094[00a00000_00000002] br p0.y, #l1096
1095[01000000_fffffd16] jump #l349
1096[421000cc_200100cc] l1096:
1096[421000cc_200100cc] add.u r51.x, r51.x, 1
1097[42500063_00cd0063] sub.u r24.w, r24.w, r51.y
1098[42500062_00cd0062] sub.u r24.z, r24.z, r51.y
1099[42500061_00cd0061] sub.u r24.y, r24.y, r51.y
1100[42500060_00cd0060] sub.u r24.x, r24.x, r51.y
1101[4250005f_00c2005f] sub.u r23.w, r23.w, r48.z
1102[4250005e_00c2005e] sub.u r23.z, r23.z, r48.z
1103[4250005d_00c2005d] sub.u r23.y, r23.y, r48.z
1104[4250005c_00c2005c] sub.u r23.x, r23.x, r48.z
1105[4250005b_00d2005b] sub.u r22.w, r22.w, r52.z
1106[4250005a_00d2005a] sub.u r22.z, r22.z, r52.z
1107[42500059_00d20059] sub.u r22.y, r22.y, r52.z
1108[42500058_00d20058] sub.u r22.x, r22.x, r52.z
1109[42500057_00d50057] sub.u r21.w, r21.w, r53.y
1110[42500056_00d50056] sub.u r21.z, r21.z, r53.y
1111[42500055_00d50055] sub.u r21.y, r21.y, r53.y
1112[42500054_00d50054] sub.u r21.x, r21.x, r53.y
1113[40700b1f_0026004e] (rpt3)mul.f r7.w, (r)r19.z, r9.z
1114[40700a23_0038004e] (rpt2)mul.f r8.w, (r)r19.z, r14.x
1115[40700b27_0041004e] (rpt3)mul.f r9.w, (r)r19.z, r16.y
1116[20144063_00000063] cov.s32f32 r24.w, r24.w
1117[20144062_00000062] cov.s32f32 r24.z, r24.z
1118[20144061_00000061] cov.s32f32 r24.y, r24.y
1119[20144060_00000060] cov.s32f32 r24.x, r24.x
1120[2014405f_0000005f] cov.s32f32 r23.w, r23.w
1121[2014405e_0000005e] cov.s32f32 r23.z, r23.z
1122[2014405d_0000005d] cov.s32f32 r23.y, r23.y
1123[2014405c_0000005c] cov.s32f32 r23.x, r23.x
1124[2014405b_0000005b] cov.s32f32 r22.w, r22.w
1125[2014405a_0000005a] cov.s32f32 r22.z, r22.z
1126[20144059_00000059] cov.s32f32 r22.y, r22.y
1127[20144058_00000058] cov.s32f32 r22.x, r22.x
1128[20144057_00000057] cov.s32f32 r21.w, r21.w
1129[20144056_00000056] cov.s32f32 r21.z, r21.z
1130[20144055_00000055] cov.s32f32 r21.y, r21.y
1131[20144054_00000054] cov.s32f32 r21.x, r21.x
1132[40700026_00380051] mul.f r9.z, r20.y, r14.x
1133[40700b4e_004a004e] (rpt3)mul.f r19.z, (r)r19.z, r18.z
1134[638f8014_00140063] mad.f32 r5.x, r24.w, r7.w, r5.x
1135[63900010_00100062] mad.f32 r4.x, r24.z, r8.x, r4.x
1136[6390800c_000c0061] mad.f32 r3.x, r24.y, r8.y, r3.x
1137[63910008_00080060] mad.f32 r2.x, r24.x, r8.z, r2.x
1138[63918013_0013005f] mad.f32 r4.w, r23.w, r8.w, r4.w
1139[6392000f_000f005e] mad.f32 r3.w, r23.z, r9.x, r3.w
1140[6392800b_000b005d] mad.f32 r2.w, r23.y, r9.y, r2.w
1141[63938012_0012005b] mad.f32 r4.z, r22.w, r9.w, r4.z
1142[6394000e_000e005a] mad.f32 r3.z, r22.z, r10.x, r3.z
1143[6394800a_000a0059] mad.f32 r2.z, r22.y, r10.y, r2.z
1144[63950006_00060058] mad.f32 r1.z, r22.x, r10.z, r1.z
1145[63930007_0007005c] mad.f32 r1.w, r23.x, r9.z, r1.w
1146[63a70011_00110057] mad.f32 r4.y, r21.w, r19.z, r4.y
1147[63a7800d_000d0056] mad.f32 r3.y, r21.z, r19.w, r3.y
1148[63a80009_00090055] mad.f32 r2.y, r21.y, r20.x, r2.y
1149[63a88005_00050054] mad.f32 r1.y, r21.x, r20.y, r1.y
1150[01000000_fffffbaa] jump #l40
1151[429000f8_10080004] l1151:
1151[429000f8_10080004] cmps.u.lt p0.x, r1.x, c2.x
1152[42984856_10080004] (nop3) cmps.u.lt hr21.z, r1.x, c2.x
1153[00000100_00000000] (rpt1)nop
1154[06820000_00000000] predt
1155[46f000d5_2010100a] shr.b r53.y, c2.z, 16
1156[465000d6_100a00c1] mull.u r53.z, r48.y, c2.z
1157[46f000d7_201000c1] shr.b r53.w, r48.y, 16
1158[465000d5_00d500c1] mull.u r53.y, r48.y, r53.y
1159[465000d7_00d7100a] mull.u r53.w, c2.z, r53.w
1160[46d000d5_201000d5] shl.b r53.y, r53.y, 16
1161[46d000d7_201000d7] shl.b r53.w, r53.w, 16
1162[421000d5_00d600d5] add.u r53.y, r53.y, r53.z
1163[421000d7_00d500d7] add.u r53.w, r53.w, r53.y
1164[46d0002c_20020000] shl.b r11.x, r0.x, 2
1165[202cc02d_00000004] mov.u32u32 r11.y, c1.x
1166[202cc02e_00000005] mov.u32u32 r11.z, c1.y
1167[00000000_00000000] nop
1168[4218182c_002c00d7] (ss)(nop3) add.u r11.x, r53.w, r11.x
1169[00000200_00000000] (rpt2)nop
1170[c0d65b2c_01800028] stg.a.u32 g[r11.y+(r11.x<<2)], r5.x, 1
1171[07820000_00000000] prede
1172[00000600_00000000] (rpt6)nop
1173[4210002f_20010004] add.u r11.w, r1.x, 1
1174[42100030_20020004] add.u r12.x, r1.x, 2
1175[42100831_20030004] (nop1) add.u r12.y, r1.x, 3
1176[429000f8_1008002f] cmps.u.lt p0.x, r11.w, c2.x
1177[4290405e_1008002f] cmps.u.lt hr23.z, r11.w, c2.x
1178[42904064_10080031] cmps.u.lt hr25.x, r12.y, c2.x
1179[4298485f_10080030] (nop3) cmps.u.lt hr23.w, r12.x, c2.x
1180[06820000_00000000] predt
1181[46f000d8_2010100a] shr.b r54.x, c2.z, 16
1182[465000d9_100a00c1] mull.u r54.y, r48.y, c2.z
1183[46f000da_201000c1] shr.b r54.z, r48.y, 16
1184[465000d8_00d800c1] mull.u r54.x, r48.y, r54.x
1185[465000da_00da100a] mull.u r54.z, c2.z, r54.z
1186[46d000d8_201000d8] shl.b r54.x, r54.x, 16
1187[46d000da_201000da] shl.b r54.z, r54.z, 16
1188[421000d8_00d900d8] add.u r54.x, r54.x, r54.y
1189[421000da_00d800da] add.u r54.z, r54.z, r54.x
1190[421000da_200100da] add.u r54.z, r54.z, 1
1191[46d00033_20020000] shl.b r12.w, r0.x, 2
1192[202cc034_00000004] mov.u32u32 r13.x, c1.x
1193[202cc035_00000005] mov.u32u32 r13.y, c1.y
1194[00000000_00000000] nop
1195[42181833_003300da] (ss)(nop3) add.u r12.w, r54.z, r12.w
1196[00000200_00000000] (rpt2)nop
1197[c0d66933_01800020] stg.a.u32 g[r13.x+(r12.w<<2)], r4.x, 1
1198[07820000_00000000] prede
1199[00000600_00000000] (rpt6)nop
1200[429808f8_10080030] (nop3) cmps.u.lt p0.x, r12.x, c2.x
1201[00000200_00000000] (rpt2)nop
1202[06820000_00000000] predt
1203[46f000db_2010100a] shr.b r54.w, c2.z, 16
1204[465000dc_100a00c1] mull.u r55.x, r48.y, c2.z
1205[46f000dd_201000c1] shr.b r55.y, r48.y, 16
1206[465000db_00db00c1] mull.u r54.w, r48.y, r54.w
1207[465000dd_00dd100a] mull.u r55.y, c2.z, r55.y
1208[46d000db_201000db] shl.b r54.w, r54.w, 16
1209[46d000dd_201000dd] shl.b r55.y, r55.y, 16
1210[421000db_00dc00db] add.u r54.w, r54.w, r55.x
1211[421000dd_00db00dd] add.u r55.y, r55.y, r54.w
1212[421000dd_200200dd] add.u r55.y, r55.y, 2
1213[46d00036_20020000] shl.b r13.z, r0.x, 2
1214[202cc037_00000004] mov.u32u32 r13.w, c1.x
1215[202cc038_00000005] mov.u32u32 r14.x, c1.y
1216[00000000_00000000] nop
1217[42181836_003600dd] (ss)(nop3) add.u r13.z, r55.y, r13.z
1218[00000200_00000000] (rpt2)nop
1219[c0d66f36_01800018] stg.a.u32 g[r13.w+(r13.z<<2)], r3.x, 1
1220[07820000_00000000] prede
1221[00000600_00000000] (rpt6)nop
1222[429808f8_10080031] (nop3) cmps.u.lt p0.x, r12.y, c2.x
1223[00000200_00000000] (rpt2)nop
1224[06820000_00000000] predt
1225[46f000de_2010100a] shr.b r55.z, c2.z, 16
1226[465000df_100a00c1] mull.u r55.w, r48.y, c2.z
1227[465000de_00de00c1] mull.u r55.z, r48.y, r55.z
1228[46d000de_201000de] shl.b r55.z, r55.z, 16
1229[46f000c1_201000c1] shr.b r48.y, r48.y, 16
1230[421000de_00df00de] add.u r55.z, r55.z, r55.w
1231[465000c1_00c1100a] mull.u r48.y, c2.z, r48.y
1232[46d000c1_201000c1] shl.b r48.y, r48.y, 16
1233[421000c1_00de00c1] add.u r48.y, r48.y, r55.z
1234[421000c1_200300c1] add.u r48.y, r48.y, 3
1235[46d00039_20020000] shl.b r14.y, r0.x, 2
1236[202cc03a_00000004] mov.u32u32 r14.z, c1.x
1237[202cc03b_00000005] mov.u32u32 r14.w, c1.y
1238[00000000_00000000] nop
1239[42181839_003900c1] (ss)(nop3) add.u r14.y, r48.y, r14.y
1240[00000200_00000000] (rpt2)nop
1241[c0d67539_01800010] stg.a.u32 g[r14.z+(r14.y<<2)], r2.x, 1
1242[07820000_00000000] prede
1243[00000600_00000000] (rpt6)nop
1244[42904ac0_100900c6] (rpt2)cmps.u.lt hr48.x, (r)r49.z, c2.y
1245[438818f8_005600c0] (ss)(nop3) and.b p0.x, hr48.x, hr21.z
1246[00000200_00000000] (rpt2)nop
1247[06820000_00000000] predt
1248[46f000c2_2010100a] shr.b r48.z, c2.z, 16
1249[465000c3_100a00c6] mull.u r48.w, r49.z, c2.z
1250[46f000c4_201000c6] shr.b r49.x, r49.z, 16
1251[465000c2_00c200c6] mull.u r48.z, r49.z, r48.z
1252[465000c4_00c4100a] mull.u r49.x, c2.z, r49.x
1253[46d000c2_201000c2] shl.b r48.z, r48.z, 16
1254[46d000c4_201000c4] shl.b r49.x, r49.x, 16
1255[421000c2_00c300c2] add.u r48.z, r48.z, r48.w
1256[421000c4_00c200c4] add.u r49.x, r49.x, r48.z
1257[46d0003c_20020000] shl.b r15.x, r0.x, 2
1258[202cc03d_00000004] mov.u32u32 r15.y, c1.x
1259[202cc03e_00000005] mov.u32u32 r15.z, c1.y
1260[00000000_00000000] nop
1261[4218183c_003c00c4] (ss)(nop3) add.u r15.x, r49.x, r15.x
1262[00000200_00000000] (rpt2)nop
1263[c0d67b3c_01800026] stg.a.u32 g[r15.y+(r15.x<<2)], r4.w, 1
1264[07820000_00000000] prede
1265[00000600_00000000] (rpt6)nop
1266[438808f8_005e00c0] (nop3) and.b p0.x, hr48.x, hr23.z
1267[00000200_00000000] (rpt2)nop
1268[06820000_00000000] predt
1269[46f000c5_2010100a] shr.b r49.y, c2.z, 16
1270[465000c9_100a00c6] mull.u r50.y, r49.z, c2.z
1271[46f000ca_201000c6] shr.b r50.z, r49.z, 16
1272[465000c5_00c500c6] mull.u r49.y, r49.z, r49.y
1273[465000ca_00ca100a] mull.u r50.z, c2.z, r50.z
1274[46d000c5_201000c5] shl.b r49.y, r49.y, 16
1275[46d000ca_201000ca] shl.b r50.z, r50.z, 16
1276[421000c5_00c900c5] add.u r49.y, r49.y, r50.y
1277[421000ca_00c500ca] add.u r50.z, r50.z, r49.y
1278[421000ca_200100ca] add.u r50.z, r50.z, 1
1279[46d0003f_20020000] shl.b r15.w, r0.x, 2
1280[202cc040_00000004] mov.u32u32 r16.x, c1.x
1281[202cc041_00000005] mov.u32u32 r16.y, c1.y
1282[00000000_00000000] nop
1283[4218183f_003f00ca] (ss)(nop3) add.u r15.w, r50.z, r15.w
1284[00000200_00000000] (rpt2)nop
1285[c0d6813f_0180001e] stg.a.u32 g[r16.x+(r15.w<<2)], r3.w, 1
1286[07820000_00000000] prede
1287[00000600_00000000] (rpt6)nop
1288[438808f8_005f00c0] (nop3) and.b p0.x, hr48.x, hr23.w
1289[00000200_00000000] (rpt2)nop
1290[06820000_00000000] predt
1291[46f000cb_2010100a] shr.b r50.w, c2.z, 16
1292[465000cc_100a00c6] mull.u r51.x, r49.z, c2.z
1293[46f000cd_201000c6] shr.b r51.y, r49.z, 16
1294[465000cb_00cb00c6] mull.u r50.w, r49.z, r50.w
1295[465000cd_00cd100a] mull.u r51.y, c2.z, r51.y
1296[46d000cb_201000cb] shl.b r50.w, r50.w, 16
1297[46d000cd_201000cd] shl.b r51.y, r51.y, 16
1298[421000cb_00cc00cb] add.u r50.w, r50.w, r51.x
1299[421000cd_00cb00cd] add.u r51.y, r51.y, r50.w
1300[421000cd_200200cd] add.u r51.y, r51.y, 2
1301[46d00042_20020000] shl.b r16.z, r0.x, 2
1302[202cc043_00000004] mov.u32u32 r16.w, c1.x
1303[202cc044_00000005] mov.u32u32 r17.x, c1.y
1304[00000000_00000000] nop
1305[42181842_004200cd] (ss)(nop3) add.u r16.z, r51.y, r16.z
1306[00000200_00000000] (rpt2)nop
1307[c0d68742_01800016] stg.a.u32 g[r16.w+(r16.z<<2)], r2.w, 1
1308[07820000_00000000] prede
1309[00000600_00000000] (rpt6)nop
1310[438808f8_006400c0] (nop3) and.b p0.x, hr48.x, hr25.x
1311[00000200_00000000] (rpt2)nop
1312[06820000_00000000] predt
1313[46f000ce_2010100a] shr.b r51.z, c2.z, 16
1314[465000cf_100a00c6] mull.u r51.w, r49.z, c2.z
1315[465000ce_00ce00c6] mull.u r51.z, r49.z, r51.z
1316[46d000ce_201000ce] shl.b r51.z, r51.z, 16
1317[46f000c6_201000c6] shr.b r49.z, r49.z, 16
1318[421000ce_00cf00ce] add.u r51.z, r51.z, r51.w
1319[465000c6_00c6100a] mull.u r49.z, c2.z, r49.z
1320[46d000c6_201000c6] shl.b r49.z, r49.z, 16
1321[421000c6_00ce00c6] add.u r49.z, r49.z, r51.z
1322[421000c6_200300c6] add.u r49.z, r49.z, 3
1323[46d00045_20020000] shl.b r17.y, r0.x, 2
1324[202cc046_00000004] mov.u32u32 r17.z, c1.x
1325[202cc047_00000005] mov.u32u32 r17.w, c1.y
1326[00000000_00000000] nop
1327[42181845_004500c6] (ss)(nop3) add.u r17.y, r49.z, r17.y
1328[00000200_00000000] (rpt2)nop
1329[c0d68d45_0180000e] stg.a.u32 g[r17.z+(r17.y<<2)], r1.w, 1
1330[07820000_00000000] prede
1331[00000600_00000000] (rpt6)nop
1332[438808f8_005600c1] (nop3) and.b p0.x, hr48.y, hr21.z
1333[00000200_00000000] (rpt2)nop
1334[06820000_00000000] predt
1335[46f000d0_2010100a] shr.b r52.x, c2.z, 16
1336[465000d1_100a00c7] mull.u r52.y, r49.w, c2.z
1337[46f000d2_201000c7] shr.b r52.z, r49.w, 16
1338[465000d0_00d000c7] mull.u r52.x, r49.w, r52.x
1339[465000d2_00d2100a] mull.u r52.z, c2.z, r52.z
1340[46d000d0_201000d0] shl.b r52.x, r52.x, 16
1341[46d000d2_201000d2] shl.b r52.z, r52.z, 16
1342[421000d0_00d100d0] add.u r52.x, r52.x, r52.y
1343[421000d2_00d000d2] add.u r52.z, r52.z, r52.x
1344[46d00048_20020000] shl.b r18.x, r0.x, 2
1345[202cc049_00000004] mov.u32u32 r18.y, c1.x
1346[202cc04a_00000005] mov.u32u32 r18.z, c1.y
1347[00000000_00000000] nop
1348[42181848_004800d2] (ss)(nop3) add.u r18.x, r52.z, r18.x
1349[00000200_00000000] (rpt2)nop
1350[c0d69348_01800024] stg.a.u32 g[r18.y+(r18.x<<2)], r4.z, 1
1351[07820000_00000000] prede
1352[00000600_00000000] (rpt6)nop
1353[438808f8_005e00c1] (nop3) and.b p0.x, hr48.y, hr23.z
1354[00000200_00000000] (rpt2)nop
1355[06820000_00000000] predt
1356[46f000d3_2010100a] shr.b r52.w, c2.z, 16
1357[465000d4_100a00c7] mull.u r53.x, r49.w, c2.z
1358[46f000d5_201000c7] shr.b r53.y, r49.w, 16
1359[465000d3_00d300c7] mull.u r52.w, r49.w, r52.w
1360[465000d5_00d5100a] mull.u r53.y, c2.z, r53.y
1361[46d000d3_201000d3] shl.b r52.w, r52.w, 16
1362[46d000d5_201000d5] shl.b r53.y, r53.y, 16
1363[421000d3_00d400d3] add.u r52.w, r52.w, r53.x
1364[421000d5_00d300d5] add.u r53.y, r53.y, r52.w
1365[421000d5_200100d5] add.u r53.y, r53.y, 1
1366[46d0004b_20020000] shl.b r18.w, r0.x, 2
1367[202cc04c_00000004] mov.u32u32 r19.x, c1.x
1368[202cc04d_00000005] mov.u32u32 r19.y, c1.y
1369[00000000_00000000] nop
1370[4218184b_004b00d5] (ss)(nop3) add.u r18.w, r53.y, r18.w
1371[00000200_00000000] (rpt2)nop
1372[c0d6994b_0180001c] stg.a.u32 g[r19.x+(r18.w<<2)], r3.z, 1
1373[07820000_00000000] prede
1374[00000600_00000000] (rpt6)nop
1375[438808f8_005f00c1] (nop3) and.b p0.x, hr48.y, hr23.w
1376[00000200_00000000] (rpt2)nop
1377[06820000_00000000] predt
1378[46f000d6_2010100a] shr.b r53.z, c2.z, 16
1379[465000d7_100a00c7] mull.u r53.w, r49.w, c2.z
1380[46f000d8_201000c7] shr.b r54.x, r49.w, 16
1381[465000d6_00d600c7] mull.u r53.z, r49.w, r53.z
1382[465000d8_00d8100a] mull.u r54.x, c2.z, r54.x
1383[46d000d6_201000d6] shl.b r53.z, r53.z, 16
1384[46d000d8_201000d8] shl.b r54.x, r54.x, 16
1385[421000d6_00d700d6] add.u r53.z, r53.z, r53.w
1386[421000d8_00d600d8] add.u r54.x, r54.x, r53.z
1387[421000d8_200200d8] add.u r54.x, r54.x, 2
1388[46d0004e_20020000] shl.b r19.z, r0.x, 2
1389[202cc04f_00000004] mov.u32u32 r19.w, c1.x
1390[202cc050_00000005] mov.u32u32 r20.x, c1.y
1391[00000000_00000000] nop
1392[4218184e_004e00d8] (ss)(nop3) add.u r19.z, r54.x, r19.z
1393[00000200_00000000] (rpt2)nop
1394[c0d69f4e_01800014] stg.a.u32 g[r19.w+(r19.z<<2)], r2.z, 1
1395[07820000_00000000] prede
1396[00000600_00000000] (rpt6)nop
1397[438808f8_006400c1] (nop3) and.b p0.x, hr48.y, hr25.x
1398[00000200_00000000] (rpt2)nop
1399[06820000_00000000] predt
1400[46f000d9_2010100a] shr.b r54.y, c2.z, 16
1401[465000da_100a00c7] mull.u r54.z, r49.w, c2.z
1402[465000d9_00d900c7] mull.u r54.y, r49.w, r54.y
1403[46d000d9_201000d9] shl.b r54.y, r54.y, 16
1404[46f000c7_201000c7] shr.b r49.w, r49.w, 16
1405[421000d9_00da00d9] add.u r54.y, r54.y, r54.z
1406[465000c7_00c7100a] mull.u r49.w, c2.z, r49.w
1407[46d000c7_201000c7] shl.b r49.w, r49.w, 16
1408[421000c7_00d900c7] add.u r49.w, r49.w, r54.y
1409[421000c7_200300c7] add.u r49.w, r49.w, 3
1410[46d00051_20020000] shl.b r20.y, r0.x, 2
1411[202cc052_00000004] mov.u32u32 r20.z, c1.x
1412[202cc053_00000005] mov.u32u32 r20.w, c1.y
1413[00000000_00000000] nop
1414[42181851_005100c7] (ss)(nop3) add.u r20.y, r49.w, r20.y
1415[00000200_00000000] (rpt2)nop
1416[c0d6a551_0180000c] stg.a.u32 g[r20.z+(r20.y<<2)], r1.z, 1
1417[07820000_00000000] prede
1418[00000600_00000000] (rpt6)nop
1419[438808f8_005600c2] (nop3) and.b p0.x, hr48.z, hr21.z
1420[00000200_00000000] (rpt2)nop
1421[06820000_00000000] predt
1422[46f000db_2010100a] shr.b r54.w, c2.z, 16
1423[465000dc_100a00c8] mull.u r55.x, r50.x, c2.z
1424[46f000dd_201000c8] shr.b r55.y, r50.x, 16
1425[465000db_00db00c8] mull.u r54.w, r50.x, r54.w
1426[465000dd_00dd100a] mull.u r55.y, c2.z, r55.y
1427[46d000db_201000db] shl.b r54.w, r54.w, 16
1428[46d000dd_201000dd] shl.b r55.y, r55.y, 16
1429[421000db_00dc00db] add.u r54.w, r54.w, r55.x
1430[421000dd_00db00dd] add.u r55.y, r55.y, r54.w
1431[46d00054_20020000] shl.b r21.x, r0.x, 2
1432[202cc055_00000004] mov.u32u32 r21.y, c1.x
1433[202cc056_00000005] mov.u32u32 r21.z, c1.y
1434[00000000_00000000] nop
1435[42181854_005400dd] (ss)(nop3) add.u r21.x, r55.y, r21.x
1436[00000200_00000000] (rpt2)nop
1437[c0d6ab54_01800022] stg.a.u32 g[r21.y+(r21.x<<2)], r4.y, 1
1438[07820000_00000000] prede
1439[00000600_00000000] (rpt6)nop
1440[438808f8_005e00c2] (nop3) and.b p0.x, hr48.z, hr23.z
1441[00000200_00000000] (rpt2)nop
1442[06820000_00000000] predt
1443[46f000de_2010100a] shr.b r55.z, c2.z, 16
1444[465000df_100a00c8] mull.u r55.w, r50.x, c2.z
1445[46f000c0_201000c8] shr.b r48.x, r50.x, 16
1446[465000de_00de00c8] mull.u r55.z, r50.x, r55.z
1447[465000c0_00c0100a] mull.u r48.x, c2.z, r48.x
1448[46d000de_201000de] shl.b r55.z, r55.z, 16
1449[46d000c0_201000c0] shl.b r48.x, r48.x, 16
1450[421000de_00df00de] add.u r55.z, r55.z, r55.w
1451[421000c0_00de00c0] add.u r48.x, r48.x, r55.z
1452[421000c0_200100c0] add.u r48.x, r48.x, 1
1453[46d00057_20020000] shl.b r21.w, r0.x, 2
1454[202cc058_00000004] mov.u32u32 r22.x, c1.x
1455[202cc059_00000005] mov.u32u32 r22.y, c1.y
1456[00000000_00000000] nop
1457[42181857_005700c0] (ss)(nop3) add.u r21.w, r48.x, r21.w
1458[00000200_00000000] (rpt2)nop
1459[c0d6b157_0180001a] stg.a.u32 g[r22.x+(r21.w<<2)], r3.y, 1
1460[07820000_00000000] prede
1461[00000600_00000000] (rpt6)nop
1462[438808f8_005f00c2] (nop3) and.b p0.x, hr48.z, hr23.w
1463[00000200_00000000] (rpt2)nop
1464[06820000_00000000] predt
1465[46f000c2_2010100a] shr.b r48.z, c2.z, 16
1466[465000c3_100a00c8] mull.u r48.w, r50.x, c2.z
1467[46f000c4_201000c8] shr.b r49.x, r50.x, 16
1468[465000c2_00c200c8] mull.u r48.z, r50.x, r48.z
1469[465000c4_00c4100a] mull.u r49.x, c2.z, r49.x
1470[46d000c2_201000c2] shl.b r48.z, r48.z, 16
1471[46d000c4_201000c4] shl.b r49.x, r49.x, 16
1472[421000c2_00c300c2] add.u r48.z, r48.z, r48.w
1473[421000c4_00c200c4] add.u r49.x, r49.x, r48.z
1474[421000c4_200200c4] add.u r49.x, r49.x, 2
1475[46d0005a_20020000] shl.b r22.z, r0.x, 2
1476[202cc05b_00000004] mov.u32u32 r22.w, c1.x
1477[202cc05c_00000005] mov.u32u32 r23.x, c1.y
1478[00000000_00000000] nop
1479[4218185a_005a00c4] (ss)(nop3) add.u r22.z, r49.x, r22.z
1480[00000200_00000000] (rpt2)nop
1481[c0d6b75a_01800012] stg.a.u32 g[r22.w+(r22.z<<2)], r2.y, 1
1482[07820000_00000000] prede
1483[00000600_00000000] (rpt6)nop
1484[42a500f9_200000c2] cmps.s.ne p0.y, hr48.z, h(0)
1485[429808fa_10080031] (nop3) cmps.u.lt p0.z, r12.y, c2.x
1486[00000200_00000000] (rpt2)nop
1487[00b0a020_00000012] brao !p0.y, !p0.z, #l1505
1488[46f000c5_2010100a] shr.b r49.y, c2.z, 16
1489[465000c6_100a00c8] mull.u r49.z, r50.x, c2.z
1490[465000c5_00c500c8] mull.u r49.y, r50.x, r49.y
1491[46d000c5_201000c5] shl.b r49.y, r49.y, 16
1492[46f000c8_201000c8] shr.b r50.x, r50.x, 16
1493[421000c5_00c600c5] add.u r49.y, r49.y, r49.z
1494[465000c8_00c8100a] mull.u r50.x, c2.z, r50.x
1495[46d000c8_201000c8] shl.b r50.x, r50.x, 16
1496[421000c8_00c500c8] add.u r50.x, r50.x, r49.y
1497[421000c8_200300c8] add.u r50.x, r50.x, 3
1498[46d00000_20020000] shl.b r0.x, r0.x, 2
1499[202cc05d_00000004] mov.u32u32 r23.y, c1.x
1500[202cc05e_00000005] mov.u32u32 r23.z, c1.y
1501[00000000_00000000] nop
1502[42181800_000000c8] (ss)(nop3) add.u r0.x, r50.x, r0.x
1503[00000200_00000000] (rpt2)nop
1504[c0d6bb00_0180000a] stg.a.u32 g[r23.y+(r0.x<<2)], r1.y, 1
1505[0b000000_00000000] l1505:
1505[0b000000_00000000] (jp)end
1506[00000000_00000000] nop
1507[00000000_00000000] nop
1508[00000000_00000000] nop
1509[00000000_00000000] nop
1510[00000000_00000000] nop
1511[00000000_00000000] nop
1512[00000000_00000000] nop
1513[00000000_00000000] nop
1514[00000000_00000000] nop
1515[00000000_00000000] nop
1516[00000000_00000000] nop
1517[00000000_00000000] nop
1518[00000000_00000000] nop
1519[00000000_00000000] nop
