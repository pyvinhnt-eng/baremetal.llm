  0[03820000_00000008] shps #l8
  1[02820000_00000007] getone #l8
  2[421000c3_27ff1009] add.u r48.w, c2.y, -1
  3[46f000c4_20011007] shr.b r49.x, c1.w, 1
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
 14[46d80804_20010000] (nop3) shl.b r1.x, r0.x, 1
 15[429b08f9_10080004] (nop3) cmps.u.ge p0.y, r1.x, c2.x
 16[00000200_00000000] (rpt2)nop
 17[00c04020_00000399] brao p0.z, p0.y, #l938
 18[421000c6_200100c1] add.u r49.z, r48.y, 1
 19[421000c7_200200c1] add.u r49.w, r48.y, 2
 20[421000c8_200300c1] add.u r50.x, r48.y, 3
 21[204cc0cc_00000000] mov.u32u32 r51.x, 0
 22[42d00ac9_101000c6] (rpt2)min.u r50.y, (r)r49.z, c4.x
 23[42100000_00001011] add.u r0.x, c4.y, r0.x
 24[204cc005_00000000] mov.u32u32 r1.y, 0
 25[204cc00c_00000000] mov.u32u32 r3.x, 0
 26[204cc00b_00000000] mov.u32u32 r2.w, 0
 27[204cc00a_00000000] mov.u32u32 r2.z, 0
 28[204cc009_00000000] mov.u32u32 r2.y, 0
 29[204cc008_00000000] mov.u32u32 r2.x, 0
 30[204cc007_00000000] mov.u32u32 r1.w, 0
 31[204cc006_00000000] mov.u32u32 r1.z, 0
 32[429340da_100600cc] l32:
 32[429340da_100600cc] cmps.u.ge hr54.z, r51.x, c1.z
 33[42ad18f9_200000da] (ss)(nop3) cmps.s.ne p0.y, hr54.z, h(0)
 34[00000200_00000000] (rpt2)nop
 35[00a00000_000002d8] br p0.y, #l763
 36[46f000ce_20101006] shr.b r51.z, c1.z, 16
 37[465000cf_100600c1] mull.u r51.w, r48.y, c1.z
 38[46f000d0_201000c1] shr.b r52.x, r48.y, 16
 39[465000ce_00ce00c1] mull.u r51.z, r48.y, r51.z
 40[465000d0_00d01006] mull.u r52.x, c1.z, r52.x
 41[46d000ce_201000ce] shl.b r51.z, r51.z, 16
 42[46d000d0_201000d0] shl.b r52.x, r52.x, 16
 43[421000ce_00cf00ce] add.u r51.z, r51.z, r51.w
 44[421000d0_00ce00d0] add.u r52.x, r52.x, r51.z
 45[421000d0_00cc00d0] add.u r52.x, r52.x, r51.x
 46[46f000d1_201000d0] shr.b r52.y, r52.x, 16
 47[465000d1_00d12049] mull.u r52.y, 73, r52.y
 48[465000d0_204900d0] mull.u r52.x, r52.x, 73
 49[46d000d1_201000d1] shl.b r52.y, r52.y, 16
 50[421000d1_00d000d1] add.u r52.y, r52.y, r52.x
 51[46f002d2_20101006] (rpt2)shr.b r52.z, c1.z, 16
 52[46580ad5_00d200c9] (rpt2)mull.u r53.y, (r)r50.y, (r)r52.z
 53[46d00ad8_201000d5] (rpt2)shl.b r54.x, (r)r53.y, 16
 54[202cc00e_00000002] mov.u32u32 r3.z, c0.z
 55[202cc00f_00000003] mov.u32u32 r3.w, c0.w
 56[4650000d_10060000] mull.u r3.y, r0.x, c1.z
 57[202cc010_00000000] mov.u32u32 r4.x, c0.x
 58[6181800d_000d0000] madsh.m16 r3.y, r0.x, r0.w, r3.y
 59[202cc011_00000001] mov.u32u32 r4.y, c0.y
 60[42101013_204100d1] (ss)add.u r4.w, r52.y, 65
 61[42100014_204500d1] add.u r5.x, r52.y, 69
 62[200cc015_000000d1] mov.u32u32 r5.y, r52.y
 63[421000d1_200100d1] add.u r52.y, r52.y, 1
 64[6180000d_000d1006] madsh.m16 r3.y, c1.z, r0.x, r3.y
 65[204cc04a_00000000] mov.u32u32 r18.z, 0
 66[204cc051_00000000] mov.u32u32 r20.y, 0
 67[204cc050_00000000] mov.u32u32 r20.x, 0
 68[c0060016_04c38027] ldg.a.u32 r5.z, g[r3.z+(r4.w<<2)], 4
 69[4210000d_00cc000d] add.u r3.y, r3.y, r51.x
 70[c006001a_04c38029] ldg.a.u32 r6.z, g[r3.z+(r5.x<<2)], 4
 71[204cc04f_00000000] mov.u32u32 r19.w, 0
 72[c006001e_01c3802b] ldg.a.u32 r7.z, g[r3.z+(r5.y<<2)], 1
 73[204cc04e_00000000] mov.u32u32 r19.z, 0
 74[204cc04d_00000000] mov.u32u32 r19.y, 0
 75[204cc04c_00000000] mov.u32u32 r19.x, 0
 76[204cc04b_00000000] mov.u32u32 r18.w, 0
 77[46d00012_2002000d] shl.b r4.z, r3.y, 2
 78[300cc0db_00000016] (sy)mov.u32u32 r54.w, r5.z
 79[200cc0dc_00000017] mov.u32u32 r55.x, r5.w
 80[200cc0dd_00000018] mov.u32u32 r55.y, r6.x
 81[200cc0de_00000019] mov.u32u32 r55.z, r6.y
 82[200cc0c2_0000001a] mov.u32u32 r48.z, r6.z
 83[200cc0c3_0000001b] mov.u32u32 r48.w, r6.w
 84[200cc0c4_0000001c] mov.u32u32 r49.x, r7.x
 85[200cc0c5_0000001d] mov.u32u32 r49.y, r7.y
 86[46d010cd_201000db] (ss)shl.b r51.y, r54.w, 16
 87[471000d2_201000db] ashr.b r52.z, r54.w, 16
 88[46d000ce_201000dc] shl.b r51.z, r55.x, 16
 89[471000d3_201000dc] ashr.b r52.w, r55.x, 16
 90[46d000cf_201000dd] shl.b r51.w, r55.y, 16
 91[471000d4_201000dd] ashr.b r53.x, r55.y, 16
 92[46d000d0_201000de] shl.b r52.x, r55.z, 16
 93[471000d5_201000de] ashr.b r53.y, r55.z, 16
 94[471000cd_201000cd] ashr.b r51.y, r51.y, 16
 95[471000db_201000c2] ashr.b r54.w, r48.z, 16
 96[471000ce_201000ce] ashr.b r51.z, r51.z, 16
 97[471000dc_201000c3] ashr.b r55.x, r48.w, 16
 98[471000cf_201000cf] ashr.b r51.w, r51.w, 16
 99[471000dd_201000c4] ashr.b r55.y, r49.x, 16
100[471000d0_201000d0] ashr.b r52.x, r52.x, 16
101[421000cd_00d200cd] add.u r51.y, r51.y, r52.z
102[421000cd_00ce00cd] add.u r51.y, r51.y, r51.z
103[46d000d2_201000c2] shl.b r52.z, r48.z, 16
104[421000cd_00d300cd] add.u r51.y, r51.y, r52.w
105[46f000ce_201000c9] shr.b r51.z, r50.y, 16
106[471000d2_201000d2] ashr.b r52.z, r52.z, 16
107[421000cd_00cf00cd] add.u r51.y, r51.y, r51.w
108[46d000d3_201000c3] shl.b r52.w, r48.w, 16
109[421000cd_00d400cd] add.u r51.y, r51.y, r53.x
110[471000d3_201000d3] ashr.b r52.w, r52.w, 16
111[421000cd_00d000cd] add.u r51.y, r51.y, r52.x
112[46d000d4_201000c4] shl.b r53.x, r49.x, 16
113[421000cd_00d500cd] add.u r51.y, r51.y, r53.y
114[471000d4_201000d4] ashr.b r53.x, r53.x, 16
115[421000cd_00d200cd] add.u r51.y, r51.y, r52.z
116[46d000d5_201000c5] shl.b r53.y, r49.y, 16
117[421000cd_00db00cd] add.u r51.y, r51.y, r54.w
118[465000d2_00ce1006] mull.u r52.z, c1.z, r51.z
119[471000d5_201000d5] ashr.b r53.y, r53.y, 16
120[421000cd_00d300cd] add.u r51.y, r51.y, r52.w
121[465000db_100600c9] mull.u r54.w, r50.y, c1.z
122[421000cd_00dc00cd] add.u r51.y, r51.y, r55.x
123[421000c2_00db00d8] add.u r48.z, r54.x, r54.w
124[421000cd_00d400cd] add.u r51.y, r51.y, r53.x
125[421000cd_00dd00cd] add.u r51.y, r51.y, r55.y
126[421000cd_00d500cd] add.u r51.y, r51.y, r53.y
127[46d000d5_201000d2] shl.b r53.y, r52.z, 16
128[421000d8_00c200d5] add.u r54.x, r53.y, r48.z
129[421000db_00cc00d8] add.u r54.w, r54.x, r51.x
130[46f000c2_201000db] shr.b r48.z, r54.w, 16
131[465000ce_204900db] mull.u r51.z, r54.w, 73
132[465000d2_00c22049] mull.u r52.z, 73, r48.z
133[46d000d5_201000d2] shl.b r53.y, r52.z, 16
134[421000d8_00ce00d5] add.u r54.x, r53.y, r51.z
135[46f009cf_201000ca] (rpt1)shr.b r51.w, (r)r50.z, 16
136[465009dc_100600ca] (rpt1)mull.u r55.x, (r)r50.z, c1.z
137[465801d3_00cf1006] (rpt1)mull.u r52.w, c1.z, (r)r51.w
138[421809c3_00dc00d9] (rpt1)add.u r48.w, (r)r54.y, (r)r55.x
139[46d009d6_201000d3] (rpt1)shl.b r53.z, (r)r52.w, 16
140[421809d9_00c300d6] (rpt1)add.u r54.y, (r)r53.z, (r)r48.w
141[421009dc_00cc00d9] (rpt1)add.u r55.x, (r)r54.y, r51.x
142[46f000c3_201000dc] shr.b r48.w, r55.x, 16
143[465000cf_204900dc] mull.u r51.w, r55.x, 73
144[46f000c4_201000dd] shr.b r49.x, r55.y, 16
145[465000d0_204900dd] mull.u r52.x, r55.y, 73
146[465801d3_00c32049] (rpt1)mull.u r52.w, 73, (r)r48.w
147[46d009d6_201000d3] (rpt1)shl.b r53.z, (r)r52.w, 16
148[421809d9_00cf00d6] (rpt1)add.u r54.y, (r)r53.z, (r)r51.w
149[471000de_201000c5] ashr.b r55.z, r49.y, 16
150[421009db_200100d8] (rpt1)add.u r54.w, (r)r54.x, 1
151[421000cd_00de00cd] add.u r51.y, r51.y, r55.z
152[4210101f_204100d8] (ss)add.u r7.w, r54.x, 65
153[42100020_204500d8] add.u r8.x, r54.x, 69
154[200cc021_000000d8] mov.u32u32 r8.y, r54.x
155[42100022_204100d9] add.u r8.z, r54.y, 65
156[42100023_204500d9] add.u r8.w, r54.y, 69
157[200cc024_000000d9] mov.u32u32 r9.x, r54.y
158[42100029_204100da] add.u r10.y, r54.z, 65
159[c0060025_04c3803f] ldg.a.u32 r9.y, g[r3.z+(r7.w<<2)], 4
160[4210002a_204500da] add.u r10.z, r54.z, 69
161[c006002c_04c38041] ldg.a.u32 r11.x, g[r3.z+(r8.x<<2)], 4
162[200cc02b_000000da] mov.u32u32 r10.w, r54.z
163[c0060030_01c38043] ldg.a.u32 r12.x, g[r3.z+(r8.y<<2)], 1
164[00000000_00000000] nop
165[c0060031_04c38045] ldg.a.u32 r12.y, g[r3.z+(r8.z<<2)], 4
166[00000000_00000000] nop
167[c0060035_04c38047] ldg.a.u32 r13.y, g[r3.z+(r8.w<<2)], 4
168[00000000_00000000] nop
169[c0060039_01c38049] ldg.a.u32 r14.y, g[r3.z+(r9.x<<2)], 1
170[00000000_00000000] nop
171[c006003a_04c38053] ldg.a.u32 r14.z, g[r3.z+(r10.y<<2)], 4
172[00000000_00000000] nop
173[c006003e_04c38055] ldg.a.u32 r15.z, g[r3.z+(r10.z<<2)], 4
174[00000000_00000000] nop
175[c0060042_01c38057] ldg.a.u32 r16.z, g[r3.z+(r10.w<<2)], 1
176[c0060043_02c4101b] ldg.a.u32 r16.w, g[r4.x+(r3.y<<3)], 2
177[300cc0c2_00000025] (sy)mov.u32u32 r48.z, r9.y
178[200cc0c3_00000026] mov.u32u32 r48.w, r9.z
179[200cc0cf_0000003b] mov.u32u32 r51.w, r14.w
180[200cc0c4_00000027] mov.u32u32 r49.x, r9.w
181[200cc0c5_00000028] mov.u32u32 r49.y, r10.x
182[200cc0d2_0000002c] mov.u32u32 r52.z, r11.x
183[200cc0d3_0000002d] mov.u32u32 r52.w, r11.y
184[200cc0d4_0000002e] mov.u32u32 r53.x, r11.z
185[200cc0d5_0000002f] mov.u32u32 r53.y, r11.w
186[200cc0d6_00000031] mov.u32u32 r53.z, r12.y
187[200cc0d7_00000032] mov.u32u32 r53.w, r12.z
188[200cc0d8_00000033] mov.u32u32 r54.x, r12.w
189[200cc0d9_00000034] mov.u32u32 r54.y, r13.x
190[200cc0dd_00000035] mov.u32u32 r55.y, r13.y
191[200cc0de_00000036] mov.u32u32 r55.z, r13.z
192[200cc0df_00000037] mov.u32u32 r55.w, r13.w
193[200cc0c0_00000038] mov.u32u32 r48.x, r14.x
194[200cc0ce_0000003a] mov.u32u32 r51.z, r14.z
195[200cc0d0_0000003c] mov.u32u32 r52.x, r15.x
196[46d01001_201000c2] (ss)shl.b r0.y, r48.z, 16
197[471000c2_201000c2] ashr.b r48.z, r48.z, 16
198[200cc045_000000cf] mov.u32u32 r17.y, r51.w
199[200cc0cf_0000003d] mov.u32u32 r51.w, r15.y
200[00000000_00000000] nop
201[47180801_20100001] (nop3) ashr.b r0.y, r0.y, 16
202[42101001_00c20001] (ss)add.u r0.y, r0.y, r48.z
203[46d000c2_201000c3] shl.b r48.z, r48.w, 16
204[471000c2_201000c2] ashr.b r48.z, r48.z, 16
205[471000c3_201000c3] ashr.b r48.w, r48.w, 16
206[200cc046_000000cf] mov.u32u32 r17.z, r51.w
207[200cc0cf_0000003e] mov.u32u32 r51.w, r15.z
208[00000000_00000000] nop
209[42101001_00c20001] (ss)add.u r0.y, r0.y, r48.z
210[200cc047_000000cf] mov.u32u32 r17.w, r51.w
211[200cc0cf_0000003f] mov.u32u32 r51.w, r15.w
212[00000000_00000000] nop
213[200cc0c2_00000001] mov.u32u32 r48.z, r0.y
214[421010c2_00c300c2] (ss)add.u r48.z, r48.z, r48.w
215[46d000c3_201000c4] shl.b r48.w, r49.x, 16
216[471000c3_201000c3] ashr.b r48.w, r48.w, 16
217[471000c4_201000c4] ashr.b r49.x, r49.x, 16
218[421000c2_00c300c2] add.u r48.z, r48.z, r48.w
219[421000c2_00c400c2] add.u r48.z, r48.z, r49.x
220[46d000c3_201000d2] shl.b r48.w, r52.z, 16
221[46d000c4_201000c5] shl.b r49.x, r49.y, 16
222[471000c3_201000c3] ashr.b r48.w, r48.w, 16
223[471000d2_201000d2] ashr.b r52.z, r52.z, 16
224[471000c4_201000c4] ashr.b r49.x, r49.x, 16
225[471000c5_201000c5] ashr.b r49.y, r49.y, 16
226[421000c2_00c400c2] add.u r48.z, r48.z, r49.x
227[421000c2_00c500c2] add.u r48.z, r48.z, r49.y
228[46d000c4_201000d3] shl.b r49.x, r52.w, 16
229[421000c2_00c300c2] add.u r48.z, r48.z, r48.w
230[46d000c5_201000d4] shl.b r49.y, r53.x, 16
231[471000c4_201000c4] ashr.b r49.x, r49.x, 16
232[471000d3_201000d3] ashr.b r52.w, r52.w, 16
233[421000c2_00d200c2] add.u r48.z, r48.z, r52.z
234[471000c5_201000c5] ashr.b r49.y, r49.y, 16
235[471000d4_201000d4] ashr.b r53.x, r53.x, 16
236[421000c2_00c400c2] add.u r48.z, r48.z, r49.x
237[46d000d2_201000d6] shl.b r52.z, r53.z, 16
238[421000c2_00d300c2] add.u r48.z, r48.z, r52.w
239[46d000c4_201000d5] shl.b r49.x, r53.y, 16
240[471000d2_201000d2] ashr.b r52.z, r52.z, 16
241[421000c2_00c500c2] add.u r48.z, r48.z, r49.y
242[471000d3_201000d6] ashr.b r52.w, r53.z, 16
243[471000c4_201000c4] ashr.b r49.x, r49.x, 16
244[471000d5_201000d5] ashr.b r53.y, r53.y, 16
245[421000c2_00d400c2] add.u r48.z, r48.z, r53.x
246[421000d2_00d300d2] add.u r52.z, r52.z, r52.w
247[471000d6_201000d9] ashr.b r53.z, r54.y, 16
248[421000c2_00c400c2] add.u r48.z, r48.z, r49.x
249[471000d4_201000d7] ashr.b r53.x, r53.w, 16
250[46d000d3_201000d7] shl.b r52.w, r53.w, 16
251[421000c2_00d500c2] add.u r48.z, r48.z, r53.y
252[471000d3_201000d3] ashr.b r52.w, r52.w, 16
253[471000d5_201000d8] ashr.b r53.y, r54.x, 16
254[421000d2_00d300d2] add.u r52.z, r52.z, r52.w
255[421000d2_00d400d2] add.u r52.z, r52.z, r53.x
256[46d000d3_201000dd] shl.b r52.w, r55.y, 16
257[46d000d4_201000d8] shl.b r53.x, r54.x, 16
258[471000d4_201000d4] ashr.b r53.x, r53.x, 16
259[421000d2_00d400d2] add.u r52.z, r52.z, r53.x
260[421000d2_00d500d2] add.u r52.z, r52.z, r53.y
261[471000d4_201000dd] ashr.b r53.x, r55.y, 16
262[46d000d5_201000d9] shl.b r53.y, r54.y, 16
263[471000d5_201000d5] ashr.b r53.y, r53.y, 16
264[421000d2_00d500d2] add.u r52.z, r52.z, r53.y
265[421000d2_00d600d2] add.u r52.z, r52.z, r53.z
266[471000d5_201000d3] ashr.b r53.y, r52.w, 16
267[421000d2_00d500d2] add.u r52.z, r52.z, r53.y
268[46d000d3_201000ce] shl.b r52.w, r51.z, 16
269[421000d2_00d400d2] add.u r52.z, r52.z, r53.x
270[471000d5_201000de] ashr.b r53.y, r55.z, 16
271[46d000d4_201000de] shl.b r53.x, r55.z, 16
272[471000d6_201000d4] ashr.b r53.z, r53.x, 16
273[421000d2_00d600d2] add.u r52.z, r52.z, r53.z
274[471000d4_201000ce] ashr.b r53.x, r51.z, 16
275[421000d2_00d500d2] add.u r52.z, r52.z, r53.y
276[471000d6_201000df] ashr.b r53.z, r55.w, 16
277[46d000d5_201000df] shl.b r53.y, r55.w, 16
278[471000d7_201000d5] ashr.b r53.w, r53.y, 16
279[421000d2_00d700d2] add.u r52.z, r52.z, r53.w
280[471000d5_201000d3] ashr.b r53.y, r52.w, 16
281[421000d2_00d600d2] add.u r52.z, r52.z, r53.z
282[471000d7_201000c0] ashr.b r53.w, r48.x, 16
283[421000d5_00d400d5] add.u r53.y, r53.y, r53.x
284[46d000d6_201000c0] shl.b r53.z, r48.x, 16
285[471000d8_201000d6] ashr.b r54.x, r53.z, 16
286[421000d2_00d800d2] add.u r52.z, r52.z, r54.x
287[421000d2_00d700d2] add.u r52.z, r52.z, r53.w
288[46d000d8_201000d0] shl.b r54.x, r52.x, 16
289[471000d0_201000d0] ashr.b r52.x, r52.x, 16
290[200cc048_000000cf] mov.u32u32 r18.x, r51.w
291[200cc0cf_00000040] mov.u32u32 r51.w, r16.x
292[200cd0dd_00000046] (ss)mov.u32u32 r55.y, r17.z
293[200cc0d9_00000045] mov.u32u32 r54.y, r17.y
294[200cc0de_00000047] mov.u32u32 r55.z, r17.w
295[200cc0ce_00000048] mov.u32u32 r51.z, r18.x
296[200cc049_000000cf] mov.u32u32 r18.y, r51.w
297[200cc0cf_00000041] mov.u32u32 r51.w, r16.y
298[46d010d4_201000d9] (ss)shl.b r53.x, r54.y, 16
299[471000d7_201000d9] ashr.b r53.w, r54.y, 16
300[471000d6_201000d4] ashr.b r53.z, r53.x, 16
301[46d000d9_201000dd] shl.b r54.y, r55.y, 16
302[421000d5_00d600d5] add.u r53.y, r53.y, r53.z
303[471000dd_201000dd] ashr.b r55.y, r55.y, 16
304[421000d5_00d700d5] add.u r53.y, r53.y, r53.w
305[471000d7_201000d8] ashr.b r53.w, r54.x, 16
306[421000d5_00d700d5] add.u r53.y, r53.y, r53.w
307[471000d8_201000d9] ashr.b r54.x, r54.y, 16
308[421000d5_00d000d5] add.u r53.y, r53.y, r52.x
309[421000d5_00d800d5] add.u r53.y, r53.y, r54.x
310[421000d5_00dd00d5] add.u r53.y, r53.y, r55.y
311[46d000d6_201000de] shl.b r53.z, r55.z, 16
312[46d000d7_201000ce] shl.b r53.w, r51.z, 16
313[46d000d9_201000cf] shl.b r54.y, r51.w, 16
314[471000d6_201000d6] ashr.b r53.z, r53.z, 16
315[471000de_201000de] ashr.b r55.z, r55.z, 16
316[471000d7_201000d7] ashr.b r53.w, r53.w, 16
317[471000ce_201000ce] ashr.b r51.z, r51.z, 16
318[471000d9_201000d9] ashr.b r54.y, r54.y, 16
319[421000d5_00d600d5] add.u r53.y, r53.y, r53.z
320[421000d5_00de00d5] add.u r53.y, r53.y, r55.z
321[421000d5_00d700d5] add.u r53.y, r53.y, r53.w
322[471000de_201000cf] ashr.b r55.z, r51.w, 16
323[421800d5_00ce00d5] (nop2) add.u r53.y, r53.y, r51.z
324[200cd0dd_00000049] (ss)mov.u32u32 r55.y, r18.y
325[46d010d8_201000dd] (ss)shl.b r54.x, r55.y, 16
326[471000d8_201000d8] ashr.b r54.x, r54.x, 16
327[471000dd_201000dd] ashr.b r55.y, r55.y, 16
328[421000d5_00d800d5] add.u r53.y, r53.y, r54.x
329[421000d5_00dd00d5] add.u r53.y, r53.y, r55.y
330[421000d5_00d900d5] add.u r53.y, r53.y, r54.y
331[421000d5_00de00d5] add.u r53.y, r53.y, r55.z
332[204cc0de_00000000] mov.u32u32 r55.z, 0
333[46d000c0_200400de] l333:
333[46d000c0_200400de] shl.b r48.x, r55.z, 4
334[421000c3_00c000d1] add.u r48.w, r52.y, r48.x
335[421009c4_00c000db] (rpt1)add.u r49.x, (r)r54.w, r48.x
336[421000df_200100da] add.u r55.w, r54.z, 1
337[421000ce_00c000df] add.u r51.z, r55.w, r48.x
338[421000d6_200400c0] add.u r53.z, r48.x, 4
339[421000cf_00d600dc] add.u r51.w, r55.x, r53.z
340[421000d7_200800c0] add.u r53.w, r48.x, 8
341[421000d0_00d700db] add.u r52.x, r54.w, r53.w
342[421000d3_00d700dc] add.u r52.w, r55.x, r53.w
343[421000d8_200c00c0] add.u r54.x, r48.x, 12
344[202cc052_00000002] mov.u32u32 r20.z, c0.z
345[202cc053_00000003] mov.u32u32 r20.w, c0.w
346[204cc00e_00000000] mov.u32u32 r3.z, 0
347[204cc018_00000000] mov.u32u32 r6.x, 0
348[204cc001_03030303] mov.u32u32 r0.y, 0x3030303
349[200cd01d_000000c3] (ss)mov.u32u32 r7.y, r48.w
350[421000c3_00d600d1] add.u r48.w, r52.y, r53.z
351[200cc01f_000000c4] mov.u32u32 r7.w, r49.x
352[421000c4_00d700d1] add.u r49.x, r52.y, r53.w
353[421000d7_00d700df] add.u r53.w, r55.w, r53.w
354[200cc020_000000c5] mov.u32u32 r8.x, r49.y
355[421000c5_00d800d1] add.u r49.y, r52.y, r54.x
356[200cc021_000000ce] mov.u32u32 r8.y, r51.z
357[421000ce_00d600db] add.u r51.z, r54.w, r53.z
358[421000d6_00d600df] add.u r53.z, r55.w, r53.z
359[421000df_00d800df] add.u r55.w, r55.w, r54.x
360[42100002_00de0012] add.u r0.z, r4.z, r55.z
361[421000de_200100de] add.u r55.z, r55.z, 1
362[200cc028_000000cf] mov.u32u32 r10.x, r51.w
363[200cc02b_000000d0] mov.u32u32 r10.w, r52.x
364[c0060022_04d4803b] ldg.a.u32 r8.z, g[r20.z+(r7.y<<2)], 4
365[200cc02c_000000d3] mov.u32u32 r11.x, r52.w
366[c0060033_04d4803f] ldg.a.u32 r12.w, g[r20.z+(r7.w<<2)], 4
367[46d0000d_20010002] shl.b r3.y, r0.z, 1
368[c006003a_04d48041] ldg.a.u32 r14.z, g[r20.z+(r8.x<<2)], 4
369[200cd026_000000c3] (ss)mov.u32u32 r9.z, r48.w
370[c006003e_04d48043] ldg.a.u32 r15.z, g[r20.z+(r8.y<<2)], 4
371[421000c3_00d800db] add.u r48.w, r54.w, r54.x
372[200cc027_000000ce] mov.u32u32 r9.w, r51.z
373[200cc029_000000d6] mov.u32u32 r10.y, r53.z
374[42100017_2001000d] add.u r5.w, r3.y, 1
375[200cc02a_000000c4] mov.u32u32 r10.z, r49.x
376[421000c4_00d800dc] add.u r49.x, r55.x, r54.x
377[200cc02d_000000d7] mov.u32u32 r11.y, r53.w
378[a0003f13_0000001b] isam.1d (u32)(xyzw)r4.w, r3.y, s#0, t#0
379[200cc02e_000000c5] mov.u32u32 r11.z, r49.y
380[200cc032_000000df] mov.u32u32 r12.z, r55.w
381[429308f9_200400de] (nop1) cmps.u.ge p0.y, r55.z, 4
382[a0003f19_0000002f] isam.1d (u32)(xyzw)r6.y, r5.w, s#0, t#0
383[200cd02f_000000c3] (ss)mov.u32u32 r11.w, r48.w
384[200cc031_000000c4] mov.u32u32 r12.y, r49.x
385[300cc002_00000033] (sy)mov.u32u32 r0.z, r12.w
386[43900045_10200013] and.b r17.y, r4.w, c8.x
387[4390000d_10200019] and.b r3.y, r6.y, c8.x
388[64098449_00013002] shrm r18.y, 2, r4.w, r0.y
389[640c8411_00013002] shrm r4.y, 2, r6.y, r0.y
390[66a28051_00516022] dp2acc.mixed.low r20.y, r8.z, r17.y, r20.y
391[66a2804f_004f6002] dp2acc.mixed.low r19.w, r0.z, r17.y, r19.w
392[200cc002_00000033] mov.u32u32 r0.z, r12.w
393[66a2804d_004d603a] dp2acc.mixed.low r19.y, r14.z, r17.y, r19.y
394[66868050_00506022] dp2acc.mixed.low r20.x, r8.z, r3.y, r20.x
395[66a28051_40516022] dp2acc.mixed.high r20.y, r8.z, r17.y, r20.y
396[66a2804f_404f6002] dp2acc.mixed.high r19.w, r0.z, r17.y, r19.w
397[200cc002_00000023] mov.u32u32 r0.z, r8.w
398[66a2804b_004b603e] dp2acc.mixed.low r18.w, r15.z, r17.y, r18.w
399[66a2804d_404d603a] dp2acc.mixed.high r19.y, r14.z, r17.y, r19.y
400[66868022_40506022] dp2acc.mixed.high r8.z, r8.z, r3.y, r20.x
401[66a48051_00516002] dp2acc.mixed.low r20.y, r0.z, r18.y, r20.y
402[200cc002_0000003b] mov.u32u32 r0.z, r14.w
403[66a28045_404b603e] dp2acc.mixed.high r17.y, r15.z, r17.y, r18.w
404[66888022_00226023] dp2acc.mixed.low r8.z, r8.w, r4.y, r8.z
405[66a4804f_004f6034] dp2acc.mixed.low r19.w, r13.x, r18.y, r19.w
406[66a4804d_004d6002] dp2acc.mixed.low r19.y, r0.z, r18.y, r19.y
407[200cc002_0000003f] mov.u32u32 r0.z, r15.w
408[6409844b_00013004] shrm r18.w, 4, r4.w, r0.y
409[66a4804f_404f6034] dp2acc.mixed.high r19.w, r13.x, r18.y, r19.w
410[6686804e_004e6033] dp2acc.mixed.low r19.z, r12.w, r3.y, r19.z
411[66a48045_00456002] dp2acc.mixed.low r17.y, r0.z, r18.y, r17.y
412[200cc002_00000023] mov.u32u32 r0.z, r8.w
413[66888023_40226023] dp2acc.mixed.high r8.w, r8.w, r4.y, r8.z
414[c006001f_04d4804d] ldg.a.u32 r7.w, g[r20.z+(r9.z<<2)], 4
415[6686804c_004c603a] dp2acc.mixed.low r19.x, r14.z, r3.y, r19.x
416[6686804a_004a603e] dp2acc.mixed.low r18.z, r15.z, r3.y, r18.z
417[66a48051_40516002] dp2acc.mixed.high r20.y, r0.z, r18.y, r20.y
418[200cc002_0000003b] mov.u32u32 r0.z, r14.w
419[64098413_00013006] shrm r4.w, 6, r4.w, r0.y
420[66868033_404e6033] dp2acc.mixed.high r12.w, r12.w, r3.y, r19.z
421[66a58051_00516024] dp2acc.mixed.low r20.y, r9.x, r18.w, r20.y
422[66a4804d_404d6002] dp2acc.mixed.high r19.y, r0.z, r18.y, r19.y
423[200cc002_0000003f] mov.u32u32 r0.z, r15.w
424[6686803a_404c603a] dp2acc.mixed.high r14.z, r14.z, r3.y, r19.x
425[6686803e_404a603e] dp2acc.mixed.high r15.z, r15.z, r3.y, r18.z
426[66a58051_40516024] dp2acc.mixed.high r20.y, r9.x, r18.w, r20.y
427[66a48049_40456002] dp2acc.mixed.high r18.y, r0.z, r18.y, r17.y
428[200cc002_00000035] mov.u32u32 r0.z, r13.y
429[66a5804d_004d603c] dp2acc.mixed.low r19.y, r15.x, r18.w, r19.y
430[66888033_00336034] dp2acc.mixed.low r12.w, r13.x, r4.y, r12.w
431[6688803a_003a603b] dp2acc.mixed.low r14.z, r14.w, r4.y, r14.z
432[66a5804f_004f6002] dp2acc.mixed.low r19.w, r0.z, r18.w, r19.w
433[200cc002_00000035] mov.u32u32 r0.z, r13.y
434[6688803e_003e603f] dp2acc.mixed.low r15.z, r15.w, r4.y, r15.z
435[66a58049_00496040] dp2acc.mixed.low r18.y, r16.x, r18.w, r18.y
436[66a5804d_404d603c] dp2acc.mixed.high r19.y, r15.x, r18.w, r19.y
437[66a5804f_404f6002] dp2acc.mixed.high r19.w, r0.z, r18.w, r19.w
438[200cc002_00000025] mov.u32u32 r0.z, r9.y
439[640c8417_00013004] shrm r5.w, 4, r6.y, r0.y
440[66888034_40336034] dp2acc.mixed.high r13.x, r13.x, r4.y, r12.w
441[6688803b_403a603b] dp2acc.mixed.high r14.w, r14.w, r4.y, r14.z
442[66898051_00516002] dp2acc.mixed.low r20.y, r0.z, r4.w, r20.y
443[200cc002_0000003d] mov.u32u32 r0.z, r15.y
444[6688803f_403e603f] dp2acc.mixed.high r15.w, r15.w, r4.y, r15.z
445[66a5804b_40496040] dp2acc.mixed.high r18.w, r16.x, r18.w, r18.y
446[668b8023_00236024] dp2acc.mixed.low r8.w, r9.x, r5.w, r8.w
447[6689804d_004d6002] dp2acc.mixed.low r19.y, r0.z, r4.w, r19.y
448[200cc002_00000041] mov.u32u32 r0.z, r16.y
449[668b8034_00346035] dp2acc.mixed.low r13.x, r13.y, r5.w, r13.x
450[668b803b_003b603c] dp2acc.mixed.low r14.w, r15.x, r5.w, r14.w
451[668b803f_003f6040] dp2acc.mixed.low r15.w, r16.x, r5.w, r15.w
452[6689804b_004b6002] dp2acc.mixed.low r18.w, r0.z, r4.w, r18.w
453[200cc002_00000025] mov.u32u32 r0.z, r9.y
454[640c8419_00013006] shrm r6.y, 6, r6.y, r0.y
455[668b8024_40236024] dp2acc.mixed.high r9.x, r9.x, r5.w, r8.w
456[668b8035_40346035] dp2acc.mixed.high r13.y, r13.y, r5.w, r13.x
457[668b803c_403b603c] dp2acc.mixed.high r15.x, r15.x, r5.w, r14.w
458[668b8040_403f6040] dp2acc.mixed.high r16.x, r16.x, r5.w, r15.w
459[66898051_40516002] dp2acc.mixed.high r20.y, r0.z, r4.w, r20.y
460[200cc002_0000003d] mov.u32u32 r0.z, r15.y
461[43900048_10200016] and.b r18.x, r5.z, c8.x
462[6689804f_004f6036] dp2acc.mixed.low r19.w, r13.z, r4.w, r19.w
463[640b043a_00013002] shrm r14.z, 2, r5.z, r0.y
464[668c8024_00246025] dp2acc.mixed.low r9.x, r9.y, r6.y, r9.x
465[668c8035_00356036] dp2acc.mixed.low r13.y, r13.z, r6.y, r13.y
466[668c803c_003c603d] dp2acc.mixed.low r15.x, r15.y, r6.y, r15.x
467[640b043b_00013004] shrm r14.w, 4, r5.z, r0.y
468[668c8040_00406041] dp2acc.mixed.low r16.x, r16.y, r6.y, r16.x
469[6689804d_404d6002] dp2acc.mixed.high r19.y, r0.z, r4.w, r19.y
470[640b0416_00013006] shrm r5.z, 6, r5.z, r0.y
471[200cc002_00000041] mov.u32u32 r0.z, r16.y
472[43900946_10200014] (rpt1)and.b r17.z, (r)r5.x, c8.x
473[4390090e_1020001a] (rpt1)and.b r3.z, (r)r6.z, c8.x
474[640d8437_00013002] shrm r13.w, 2, r6.w, r0.y
475[640d8438_00013004] shrm r14.x, 4, r6.w, r0.y
476[43900010_1020001c] and.b r4.x, r7.x, c8.x
477[640d1426_00013002] (ss)shrm r9.z, 2, r6.z, r0.y
478[640d0433_00013004] shrm r12.w, 4, r6.z, r0.y
479[640e043e_00013004] shrm r15.z, 4, r7.x, r0.y
480[640a0423_00013002] shrm r8.w, 2, r5.x, r0.y
481[640a8434_00013002] shrm r13.x, 2, r5.y, r0.y
482[6689804f_404f6036] dp2acc.mixed.high r19.w, r13.z, r4.w, r19.w
483[668c8025_40246025] dp2acc.mixed.high r9.y, r9.y, r6.y, r9.x
484[668c803d_403c603d] dp2acc.mixed.high r15.y, r15.y, r6.y, r15.x
485[668c8041_40406041] dp2acc.mixed.high r16.y, r16.y, r6.y, r16.x
486[640d841b_00013006] shrm r6.w, 6, r6.w, r0.y
487[640d041a_00013006] shrm r6.z, 6, r6.z, r0.y
488[668c8036_40356036] dp2acc.mixed.high r13.z, r13.z, r6.y, r13.y
489[66898013_404b6002] dp2acc.mixed.high r4.w, r0.z, r4.w, r18.w
490[c0060049_04d4804f] ldg.a.u32 r18.y, g[r20.z+(r9.w<<2)], 4
491[640a0424_00013004] shrm r9.x, 4, r5.x, r0.y
492[640e043c_00013002] shrm r15.x, 2, r7.x, r0.y
493[640a8435_00013004] shrm r13.y, 4, r5.y, r0.y
494[640a0414_00013006] shrm r5.x, 6, r5.x, r0.y
495[640e041c_00013006] shrm r7.x, 6, r7.x, r0.y
496[640a8415_00013006] shrm r5.y, 6, r5.y, r0.y
497[200cc001_00000016] mov.u32u32 r0.y, r5.z
498[c0060016_04d48051] ldg.a.u32 r5.z, g[r20.z+(r10.x<<2)], 4
499[76a3004d_004d6016] (sy)dp2acc.mixed.low r19.y, r5.z, r17.z, r19.y
500[6687003d_003d6016] dp2acc.mixed.low r15.y, r5.z, r3.z, r15.y
501[200cc002_00000017] mov.u32u32 r0.z, r5.w
502[66a30051_0051601f] dp2acc.mixed.low r20.y, r7.w, r17.z, r20.y
503[66a3004d_404d6016] dp2acc.mixed.high r19.y, r5.z, r17.z, r19.y
504[66870016_403d6016] dp2acc.mixed.high r5.z, r5.z, r3.z, r15.y
505[66a3004f_004f6049] dp2acc.mixed.low r19.w, r18.y, r17.z, r19.w
506[66a30051_4051601f] dp2acc.mixed.high r20.y, r7.w, r17.z, r20.y
507[6691804d_004d6002] dp2acc.mixed.low r19.y, r0.z, r8.w, r19.y
508[66930016_00166017] dp2acc.mixed.low r5.z, r5.w, r9.z, r5.z
509[200cc002_00000017] mov.u32u32 r0.z, r5.w
510[66a3004f_404f6049] dp2acc.mixed.high r19.w, r18.y, r17.z, r19.w
511[66918051_00516020] dp2acc.mixed.low r20.y, r8.x, r8.w, r20.y
512[66930017_40166017] dp2acc.mixed.high r5.w, r5.w, r9.z, r5.z
513[6691804d_404d6002] dp2acc.mixed.high r19.y, r0.z, r8.w, r19.y
514[200cc002_00000015] mov.u32u32 r0.z, r5.y
515[6691804f_004f604a] dp2acc.mixed.low r19.w, r18.z, r8.w, r19.w
516[66998017_00176018] dp2acc.mixed.low r5.w, r6.x, r12.w, r5.w
517[6692004d_004d6018] dp2acc.mixed.low r19.y, r6.x, r9.x, r19.y
518[66918051_40516020] dp2acc.mixed.high r20.y, r8.x, r8.w, r20.y
519[6691804f_404f604a] dp2acc.mixed.high r19.w, r18.z, r8.w, r19.w
520[66870025_0025601f] dp2acc.mixed.low r9.y, r7.w, r3.z, r9.y
521[6692004d_404d6018] dp2acc.mixed.high r19.y, r6.x, r9.x, r19.y
522[66998018_40176018] dp2acc.mixed.high r6.x, r6.x, r12.w, r5.w
523[66870036_00366049] dp2acc.mixed.low r13.z, r18.y, r3.z, r13.z
524[66920051_00516021] dp2acc.mixed.low r20.y, r8.y, r9.x, r20.y
525[668a004d_004d6019] dp2acc.mixed.low r19.y, r6.y, r5.x, r19.y
526[668d0018_00186019] dp2acc.mixed.low r6.x, r6.y, r6.z, r6.x
527[6692004f_004f604b] dp2acc.mixed.low r19.w, r18.w, r9.x, r19.w
528[6687001f_4025601f] dp2acc.mixed.high r7.w, r7.w, r3.z, r9.y
529[668a004d_404d6019] dp2acc.mixed.high r19.y, r6.y, r5.x, r19.y
530[668d0019_40186019] dp2acc.mixed.high r6.y, r6.y, r6.z, r6.x
531[c0060015_04d48053] ldg.a.u32 r5.y, g[r20.z+(r10.y<<2)], 4
532[66870049_40366049] dp2acc.mixed.high r18.y, r18.y, r3.z, r13.z
533[66920051_40516021] dp2acc.mixed.high r20.y, r8.y, r9.x, r20.y
534[6692004f_404f604b] dp2acc.mixed.high r19.w, r18.w, r9.x, r19.w
535[6693001f_001f6020] dp2acc.mixed.low r7.w, r8.x, r9.z, r7.w
536[66930049_0049604a] dp2acc.mixed.low r18.y, r18.z, r9.z, r18.y
537[668a0051_00516022] dp2acc.mixed.low r20.y, r8.z, r5.x, r20.y
538[668a004f_004f604c] dp2acc.mixed.low r19.w, r19.x, r5.x, r19.w
539[66930020_401f6020] dp2acc.mixed.high r8.x, r8.x, r9.z, r7.w
540[6693004a_4049604a] dp2acc.mixed.high r18.z, r18.z, r9.z, r18.y
541[668a0051_40516022] dp2acc.mixed.high r20.y, r8.z, r5.x, r20.y
542[668a004f_404f604c] dp2acc.mixed.high r19.w, r19.x, r5.x, r19.w
543[66998020_00206021] dp2acc.mixed.low r8.x, r8.y, r12.w, r8.x
544[6699804a_004ae04b] (nop2) dp2acc.mixed.low r18.z, r18.w, r12.w, r18.z
545[66998021_40206021] dp2acc.mixed.high r8.y, r8.y, r12.w, r8.x
546[6699804b_404ae04b] (nop2) dp2acc.mixed.high r18.w, r18.w, r12.w, r18.z
547[668d0021_00216022] dp2acc.mixed.low r8.y, r8.z, r6.z, r8.y
548[668d004b_004be04c] (nop2) dp2acc.mixed.low r18.w, r19.x, r6.z, r18.w
549[668d0022_40216022] dp2acc.mixed.high r8.z, r8.z, r6.z, r8.y
550[668d004c_404b604c] dp2acc.mixed.high r19.x, r19.x, r6.z, r18.w
551[76a30013_00136015] (sy)dp2acc.mixed.low r4.w, r5.y, r17.z, r4.w
552[66870041_00416015] dp2acc.mixed.low r16.y, r5.y, r3.z, r16.y
553[200cc00d_00000018] mov.u32u32 r3.y, r6.x
554[00000000_00000000] nop
555[66a30046_40136015] dp2acc.mixed.high r17.z, r5.y, r17.z, r4.w
556[66870015_4041e015] (nop2) dp2acc.mixed.high r5.y, r5.y, r3.z, r16.y
557[66918046_00466016] dp2acc.mixed.low r17.z, r5.z, r8.w, r17.z
558[66930015_0015e016] (nop2) dp2acc.mixed.low r5.y, r5.z, r9.z, r5.y
559[66918023_40466016] dp2acc.mixed.high r8.w, r5.z, r8.w, r17.z
560[66930016_4015e016] (nop2) dp2acc.mixed.high r5.z, r5.z, r9.z, r5.y
561[66920023_00236017] dp2acc.mixed.low r8.w, r5.w, r9.x, r8.w
562[66998016_0016e017] (nop2) dp2acc.mixed.low r5.z, r5.w, r12.w, r5.z
563[66920024_40236017] dp2acc.mixed.high r9.x, r5.w, r9.x, r8.w
564[66998017_4016e017] (nop2) dp2acc.mixed.high r5.w, r5.w, r12.w, r5.z
565[668a0024_0024600d] dp2acc.mixed.low r9.x, r3.y, r5.x, r9.x
566[200cc00d_00000018] mov.u32u32 r3.y, r6.x
567[668d0017_0017e018] (nop2) dp2acc.mixed.low r5.w, r6.x, r6.z, r5.w
568[668a0014_4024600d] dp2acc.mixed.high r5.x, r3.y, r5.x, r9.x
569[c0060023_04d48055] ldg.a.u32 r8.w, g[r20.z+(r10.z<<2)], 4
570[00001000_00000000] (ss)nop
571[c0060027_04d48057] ldg.a.u32 r9.w, g[r20.z+(r10.w<<2)], 4
572[668d0018_40176018] dp2acc.mixed.high r6.x, r6.x, r6.z, r5.w
573[300cc00e_00000023] (sy)mov.u32u32 r3.z, r8.w
574[6687804c_004c6027] dp2acc.mixed.low r19.x, r9.w, r3.w, r19.x
575[66878822_00226023] (nop1) dp2acc.mixed.low r8.z, r8.w, r3.w, r8.z
576[66a38051_0051600e] dp2acc.mixed.low r20.y, r3.z, r17.w, r20.y
577[200cc00e_00000023] mov.u32u32 r3.z, r8.w
578[66878023_4022e023] (nop2) dp2acc.mixed.high r8.w, r8.w, r3.w, r8.z
579[66a38051_4051600e] dp2acc.mixed.high r20.y, r3.z, r17.w, r20.y
580[200cc00e_00000025] mov.u32u32 r3.z, r9.y
581[669b8823_00236024] (nop1) dp2acc.mixed.low r8.w, r9.x, r13.w, r8.w
582[669a0851_0051e024] (nop3) dp2acc.mixed.low r20.y, r9.x, r13.x, r20.y
583[669a0051_40516024] dp2acc.mixed.high r20.y, r9.x, r13.x, r20.y
584[669b8024_4023e024] (nop2) dp2acc.mixed.high r9.x, r9.x, r13.w, r8.w
585[669a8051_0051600e] dp2acc.mixed.low r20.y, r3.z, r13.y, r20.y
586[200cc00e_00000025] mov.u32u32 r3.z, r9.y
587[669c0024_0024e025] (nop2) dp2acc.mixed.low r9.x, r9.y, r14.x, r9.x
588[669a8051_4051600e] dp2acc.mixed.high r20.y, r3.z, r13.y, r20.y
589[200cc00e_00000027] mov.u32u32 r3.z, r9.w
590[669c0825_40246025] (nop1) dp2acc.mixed.high r9.y, r9.y, r14.x, r9.x
591[66810051_00516026] dp2acc.mixed.low r20.y, r9.z, r0.z, r20.y
592[66a3804f_004f600e] dp2acc.mixed.low r19.w, r3.z, r17.w, r19.w
593[200cc00e_00000027] mov.u32u32 r3.z, r9.w
594[66878027_404c6027] dp2acc.mixed.high r9.w, r9.w, r3.w, r19.x
595[c0060049_04d48059] ldg.a.u32 r18.y, g[r20.z+(r11.x<<2)], 4
596[c006001f_04d4805b] ldg.a.u32 r7.w, g[r20.z+(r11.y<<2)], 4
597[00001000_00000000] (ss)nop
598[c006002b_04d4805d] ldg.a.u32 r10.w, g[r20.z+(r11.z<<2)], 4
599[66810051_40516026] dp2acc.mixed.high r20.y, r9.z, r0.z, r20.y
600[668d8025_00256026] dp2acc.mixed.low r9.y, r9.z, r6.w, r9.y
601[66a3804f_404f600e] dp2acc.mixed.high r19.w, r3.z, r17.w, r19.w
602[200cc00e_00000029] mov.u32u32 r3.z, r10.y
603[669b8027_00276028] dp2acc.mixed.low r9.w, r10.x, r13.w, r9.w
604[668d8026_40256026] dp2acc.mixed.high r9.z, r9.z, r6.w, r9.y
605[669a084f_004fe028] (nop3) dp2acc.mixed.low r19.w, r10.x, r13.x, r19.w
606[669a004f_404f6028] dp2acc.mixed.high r19.w, r10.x, r13.x, r19.w
607[669b8028_4027e028] (nop2) dp2acc.mixed.high r10.x, r10.x, r13.w, r9.w
608[669a804f_004f600e] dp2acc.mixed.low r19.w, r3.z, r13.y, r19.w
609[200cc00e_00000029] mov.u32u32 r3.z, r10.y
610[669c0028_0028e029] (nop2) dp2acc.mixed.low r10.x, r10.y, r14.x, r10.x
611[669a804f_404f600e] dp2acc.mixed.high r19.w, r3.z, r13.y, r19.w
612[669c0029_4028e029] (nop2) dp2acc.mixed.high r10.y, r10.y, r14.x, r10.x
613[6681004f_004f602a] dp2acc.mixed.low r19.w, r10.z, r0.z, r19.w
614[668d8029_0029e02a] (nop2) dp2acc.mixed.low r10.y, r10.z, r6.w, r10.y
615[6681004f_404f602a] dp2acc.mixed.high r19.w, r10.z, r0.z, r19.w
616[668d802a_4029602a] dp2acc.mixed.high r10.z, r10.z, r6.w, r10.y
617[300cc00e_00000049] (sy)mov.u32u32 r3.z, r18.y
618[66a38014_0014601f] dp2acc.mixed.low r5.x, r7.w, r17.w, r5.x
619[66878018_0018601f] dp2acc.mixed.low r6.x, r7.w, r3.w, r6.x
620[66a40051_0051602b] dp2acc.mixed.low r20.y, r10.w, r18.x, r20.y
621[66a3804d_004d600e] dp2acc.mixed.low r19.y, r3.z, r17.w, r19.y
622[200cc00e_00000049] mov.u32u32 r3.z, r18.y
623[66880026_0026602b] dp2acc.mixed.low r9.z, r10.w, r4.x, r9.z
624[66a40851_4051602b] (nop1) dp2acc.mixed.high r20.y, r10.w, r18.x, r20.y
625[66878019_0019600e] dp2acc.mixed.low r6.y, r3.z, r3.w, r6.y
626[200cc00e_00000049] mov.u32u32 r3.z, r18.y
627[669d0051_0051602c] dp2acc.mixed.low r20.y, r11.x, r14.z, r20.y
628[6688082b_4026602b] (nop1) dp2acc.mixed.high r10.w, r10.w, r4.x, r9.z
629[66a3804d_404d600e] dp2acc.mixed.high r19.y, r3.z, r17.w, r19.y
630[66a38047_4014601f] dp2acc.mixed.high r17.w, r7.w, r17.w, r5.x
631[200cc00e_00000049] mov.u32u32 r3.z, r18.y
632[6687801f_4018601f] dp2acc.mixed.high r7.w, r7.w, r3.w, r6.x
633[669a004d_004d604a] dp2acc.mixed.low r19.y, r18.z, r13.x, r19.y
634[669a0047_00476020] dp2acc.mixed.low r17.w, r8.x, r13.x, r17.w
635[66878049_4019600e] dp2acc.mixed.high r18.y, r3.z, r3.w, r6.y
636[200cc00e_0000004b] mov.u32u32 r3.z, r18.w
637[669a004d_404d604a] dp2acc.mixed.high r19.y, r18.z, r13.x, r19.y
638[669a0034_40476020] dp2acc.mixed.high r13.x, r8.x, r13.x, r17.w
639[669b801f_001f6020] dp2acc.mixed.low r7.w, r8.x, r13.w, r7.w
640[669b8049_0049604a] dp2acc.mixed.low r18.y, r18.z, r13.w, r18.y
641[669a804d_004d600e] dp2acc.mixed.low r19.y, r3.z, r13.y, r19.y
642[669a8034_00346021] dp2acc.mixed.low r13.x, r8.y, r13.y, r13.x
643[200cc00e_0000004b] mov.u32u32 r3.z, r18.w
644[669b8020_401f6020] dp2acc.mixed.high r8.x, r8.x, r13.w, r7.w
645[669b804a_4049604a] dp2acc.mixed.high r18.z, r18.z, r13.w, r18.y
646[669d0051_4051602c] dp2acc.mixed.high r20.y, r11.x, r14.z, r20.y
647[669a804d_404d600e] dp2acc.mixed.high r19.y, r3.z, r13.y, r19.y
648[669a8035_40346021] dp2acc.mixed.high r13.y, r8.y, r13.y, r13.x
649[669c0020_00206021] dp2acc.mixed.low r8.x, r8.y, r14.x, r8.x
650[669c004a_004a604b] dp2acc.mixed.low r18.z, r18.w, r14.x, r18.z
651[6681004d_004d604c] dp2acc.mixed.low r19.y, r19.x, r0.z, r19.y
652[66810035_00356022] dp2acc.mixed.low r13.y, r8.z, r0.z, r13.y
653[669c0021_40206021] dp2acc.mixed.high r8.y, r8.y, r14.x, r8.x
654[669c004b_404a604b] dp2acc.mixed.high r18.w, r18.w, r14.x, r18.z
655[6681004d_404d604c] dp2acc.mixed.high r19.y, r19.x, r0.z, r19.y
656[66810002_40356022] dp2acc.mixed.high r0.z, r8.z, r0.z, r13.y
657[c0060033_04d4805f] ldg.a.u32 r12.w, g[r20.z+(r11.w<<2)], 4
658[c0060013_04d48063] ldg.a.u32 r4.w, g[r20.z+(r12.y<<2)], 4
659[c0060017_04d48065] ldg.a.u32 r5.w, g[r20.z+(r12.z<<2)], 4
660[668d8021_00216022] dp2acc.mixed.low r8.y, r8.z, r6.w, r8.y
661[668d804b_004b604c] dp2acc.mixed.low r18.w, r19.x, r6.w, r18.w
662[200cc00e_0000002d] mov.u32u32 r3.z, r11.y
663[669e002b_002b602c] dp2acc.mixed.low r10.w, r11.x, r15.x, r10.w
664[668d8022_40216022] dp2acc.mixed.high r8.z, r8.z, r6.w, r8.y
665[668d804c_404b604c] dp2acc.mixed.high r19.x, r19.x, r6.w, r18.w
666[669d8051_0051600e] dp2acc.mixed.low r20.y, r3.z, r14.w, r20.y
667[200cc00e_0000002d] mov.u32u32 r3.z, r11.y
668[669e002c_402be02c] (nop2) dp2acc.mixed.high r11.x, r11.x, r15.x, r10.w
669[669d8051_4051600e] dp2acc.mixed.high r20.y, r3.z, r14.w, r20.y
670[669f002c_002ce02d] (nop2) dp2acc.mixed.low r11.x, r11.y, r15.z, r11.x
671[66808051_0051602e] dp2acc.mixed.low r20.y, r11.z, r0.y, r20.y
672[669f002d_402ce02d] (nop2) dp2acc.mixed.high r11.y, r11.y, r15.z, r11.x
673[66808051_4051602e] dp2acc.mixed.high r20.y, r11.z, r0.y, r20.y
674[668e082d_002de02e] (nop3) dp2acc.mixed.low r11.y, r11.z, r7.x, r11.y
675[668e0050_402d602e] dp2acc.mixed.high r20.x, r11.z, r7.x, r11.y
676[76a4004f_004f6033] (sy)dp2acc.mixed.low r19.w, r12.w, r18.x, r19.w
677[6688002a_002a6033] dp2acc.mixed.low r10.z, r12.w, r4.x, r10.z
678[66a4004d_004d6013] dp2acc.mixed.low r19.y, r4.w, r18.x, r19.y
679[66a40002_00026017] dp2acc.mixed.low r0.z, r5.w, r18.x, r0.z
680[66a4004f_404f6033] dp2acc.mixed.high r19.w, r12.w, r18.x, r19.w
681[66880022_00226017] dp2acc.mixed.low r8.z, r5.w, r4.x, r8.z
682[6688004c_004c6013] dp2acc.mixed.low r19.x, r4.w, r4.x, r19.x
683[200cc00d_00000018] mov.u32u32 r3.y, r6.x
684[669d004f_004f6034] dp2acc.mixed.low r19.w, r13.x, r14.z, r19.w
685[200cc00e_00000035] mov.u32u32 r3.z, r13.y
686[66a4004d_404d6013] dp2acc.mixed.high r19.y, r4.w, r18.x, r19.y
687[66880033_402a6033] dp2acc.mixed.high r12.w, r12.w, r4.x, r10.z
688[669d004f_404f6034] dp2acc.mixed.high r19.w, r13.x, r14.z, r19.w
689[66880013_404c6013] dp2acc.mixed.high r4.w, r4.w, r4.x, r19.x
690[66a40048_40026017] dp2acc.mixed.high r18.x, r5.w, r18.x, r0.z
691[66880017_40226017] dp2acc.mixed.high r5.w, r5.w, r4.x, r8.z
692[669d004d_004d6014] dp2acc.mixed.low r19.y, r5.x, r14.z, r19.y
693[669e0033_00336034] dp2acc.mixed.low r12.w, r13.x, r15.x, r12.w
694[669d804f_004f600e] dp2acc.mixed.low r19.w, r3.z, r14.w, r19.w
695[669e0013_00136014] dp2acc.mixed.low r4.w, r5.x, r15.x, r4.w
696[669d0048_0048600d] dp2acc.mixed.low r18.x, r3.y, r14.z, r18.x
697[669e0017_00176018] dp2acc.mixed.low r5.w, r6.x, r15.x, r5.w
698[200cc00e_00000035] mov.u32u32 r3.z, r13.y
699[200cc00d_00000018] mov.u32u32 r3.y, r6.x
700[669d004d_404d6014] dp2acc.mixed.high r19.y, r5.x, r14.z, r19.y
701[669e0034_40336034] dp2acc.mixed.high r13.x, r13.x, r15.x, r12.w
702[669d804f_404f600e] dp2acc.mixed.high r19.w, r3.z, r14.w, r19.w
703[669e0018_40176018] dp2acc.mixed.high r6.x, r6.x, r15.x, r5.w
704[669e0014_40136014] dp2acc.mixed.high r5.x, r5.x, r15.x, r4.w
705[669d003a_4048600d] dp2acc.mixed.high r14.z, r3.y, r14.z, r18.x
706[200cc00e_00000015] mov.u32u32 r3.z, r5.y
707[669f0034_00346035] dp2acc.mixed.low r13.x, r13.y, r15.z, r13.x
708[669f0018_00186019] dp2acc.mixed.low r6.x, r6.y, r15.z, r6.x
709[669f0014_00146015] dp2acc.mixed.low r5.x, r5.y, r15.z, r5.x
710[669d803a_003a6019] dp2acc.mixed.low r14.z, r6.y, r14.w, r14.z
711[669d804d_004d600e] dp2acc.mixed.low r19.y, r3.z, r14.w, r19.y
712[200cc00e_00000015] mov.u32u32 r3.z, r5.y
713[669f0035_40346035] dp2acc.mixed.high r13.y, r13.y, r15.z, r13.x
714[669f0015_40146015] dp2acc.mixed.high r5.y, r5.y, r15.z, r5.x
715[6680804f_004f6036] dp2acc.mixed.low r19.w, r13.z, r0.y, r19.w
716[669d804d_404d600e] dp2acc.mixed.high r19.y, r3.z, r14.w, r19.y
717[669d803b_403a6019] dp2acc.mixed.high r14.w, r6.y, r14.w, r14.z
718[669f0019_40186019] dp2acc.mixed.high r6.y, r6.y, r15.z, r6.x
719[668e0035_00356036] dp2acc.mixed.low r13.y, r13.z, r7.x, r13.y
720[668e0015_00156016] dp2acc.mixed.low r5.y, r5.z, r7.x, r5.y
721[6680804d_004d6016] dp2acc.mixed.low r19.y, r5.z, r0.y, r19.y
722[6680803b_003b601a] dp2acc.mixed.low r14.w, r6.z, r0.y, r14.w
723[668e0019_0019601a] dp2acc.mixed.low r6.y, r6.z, r7.x, r6.y
724[6680804f_404f6036] dp2acc.mixed.high r19.w, r13.z, r0.y, r19.w
725[668e004e_40356036] dp2acc.mixed.high r19.z, r13.z, r7.x, r13.y
726[668e004c_40156016] dp2acc.mixed.high r19.x, r5.z, r7.x, r5.y
727[6680804d_404d6016] dp2acc.mixed.high r19.y, r5.z, r0.y, r19.y
728[6680804b_403b601a] dp2acc.mixed.high r18.w, r6.z, r0.y, r14.w
729[668e004a_4019601a] dp2acc.mixed.high r18.z, r6.z, r7.x, r6.y
730[00a00000_00000002] br p0.y, #l732
731[01000000_fffffe72] jump #l333
732[421000cc_200100cc] l732:
732[421000cc_200100cc] add.u r51.x, r51.x, 1
733[42500051_00cd0051] sub.u r20.y, r20.y, r51.y
734[42500050_00cd0050] sub.u r20.x, r20.x, r51.y
735[4250004f_00c2004f] sub.u r19.w, r19.w, r48.z
736[4250004e_00c2004e] sub.u r19.z, r19.z, r48.z
737[4250004d_00d2004d] sub.u r19.y, r19.y, r52.z
738[4250004c_00d2004c] sub.u r19.x, r19.x, r52.z
739[4250004b_00d5004b] sub.u r18.w, r18.w, r53.y
740[4250004a_00d5004a] sub.u r18.z, r18.z, r53.y
741[4070091b_001e0043] (rpt1)mul.f r6.w, (r)r16.w, r7.z
742[4070001d_00300043] mul.f r7.y, r16.w, r12.x
743[4070091f_00390043] (rpt1)mul.f r7.w, (r)r16.w, r14.y
744[20144051_00000051] cov.s32f32 r20.y, r20.y
745[20144050_00000050] cov.s32f32 r20.x, r20.x
746[2014404f_0000004f] cov.s32f32 r19.w, r19.w
747[2014404e_0000004e] cov.s32f32 r19.z, r19.z
748[2014404d_0000004d] cov.s32f32 r19.y, r19.y
749[2014404c_0000004c] cov.s32f32 r19.x, r19.x
750[2014404b_0000004b] cov.s32f32 r18.w, r18.w
751[2014404a_0000004a] cov.s32f32 r18.z, r18.z
752[4070001e_00300044] mul.f r7.z, r17.x, r12.x
753[40700943_00420043] (rpt1)mul.f r16.w, (r)r16.w, r16.z
754[638d800c_000c0051] mad.f32 r3.x, r20.y, r6.w, r3.x
755[638e0008_00080050] mad.f32 r2.x, r20.x, r7.x, r2.x
756[638e800b_000b004f] mad.f32 r2.w, r19.w, r7.y, r2.w
757[638f800a_000a004d] mad.f32 r2.z, r19.y, r7.w, r2.z
758[63900006_0006004c] mad.f32 r1.z, r19.x, r8.x, r1.z
759[638f0007_0007004e] mad.f32 r1.w, r19.z, r7.z, r1.w
760[63a18009_0009004b] mad.f32 r2.y, r18.w, r16.w, r2.y
761[63a20005_0005004a] mad.f32 r1.y, r18.z, r17.x, r1.y
762[01000000_fffffd26] jump #l32
763[429000f8_10080004] l763:
763[429000f8_10080004] cmps.u.lt p0.x, r1.x, c2.x
764[42984842_10080004] (nop3) cmps.u.lt hr16.z, r1.x, c2.x
765[00000100_00000000] (rpt1)nop
766[06820000_00000000] predt
767[46f000c5_2010100a] shr.b r49.y, c2.z, 16
768[465000c9_100a00c1] mull.u r50.y, r48.y, c2.z
769[46f000ca_201000c1] shr.b r50.z, r48.y, 16
770[465000c5_00c500c1] mull.u r49.y, r48.y, r49.y
771[465000ca_00ca100a] mull.u r50.z, c2.z, r50.z
772[46d000c5_201000c5] shl.b r49.y, r49.y, 16
773[46d000ca_201000ca] shl.b r50.z, r50.z, 16
774[421000c5_00c900c5] add.u r49.y, r49.y, r50.y
775[421000ca_00c500ca] add.u r50.z, r50.z, r49.y
776[46d00022_20010000] shl.b r8.z, r0.x, 1
777[202cc023_00000004] mov.u32u32 r8.w, c1.x
778[202cc024_00000005] mov.u32u32 r9.x, c1.y
779[00000000_00000000] nop
780[42181822_002200ca] (ss)(nop3) add.u r8.z, r50.z, r8.z
781[00000200_00000000] (rpt2)nop
782[c0d64722_01800018] stg.a.u32 g[r8.w+(r8.z<<2)], r3.x, 1
783[07820000_00000000] prede
784[00000600_00000000] (rpt6)nop
785[42180804_20010004] (nop3) add.u r1.x, r1.x, 1
786[429000f8_10080004] cmps.u.lt p0.x, r1.x, c2.x
787[42984808_10080004] (nop3) cmps.u.lt hr2.x, r1.x, c2.x
788[00000100_00000000] (rpt1)nop
789[06820000_00000000] predt
790[46f000cb_2010100a] shr.b r50.w, c2.z, 16
791[465000cc_100a00c1] mull.u r51.x, r48.y, c2.z
792[465000cb_00cb00c1] mull.u r50.w, r48.y, r50.w
793[46d000cb_201000cb] shl.b r50.w, r50.w, 16
794[46f000c1_201000c1] shr.b r48.y, r48.y, 16
795[421000cb_00cc00cb] add.u r50.w, r50.w, r51.x
796[465000c1_00c1100a] mull.u r48.y, c2.z, r48.y
797[46d000c1_201000c1] shl.b r48.y, r48.y, 16
798[421000c1_00cb00c1] add.u r48.y, r48.y, r50.w
799[421000c1_200100c1] add.u r48.y, r48.y, 1
800[46d00025_20010000] shl.b r9.y, r0.x, 1
801[202cc026_00000004] mov.u32u32 r9.z, c1.x
802[202cc027_00000005] mov.u32u32 r9.w, c1.y
803[00000000_00000000] nop
804[42181825_002500c1] (ss)(nop3) add.u r9.y, r48.y, r9.y
805[00000200_00000000] (rpt2)nop
806[c0d64d25_01800010] stg.a.u32 g[r9.z+(r9.y<<2)], r2.x, 1
807[07820000_00000000] prede
808[00000600_00000000] (rpt6)nop
809[42904ada_100900c6] (rpt2)cmps.u.lt hr54.z, (r)r49.z, c2.y
810[438818f8_004200da] (ss)(nop3) and.b p0.x, hr54.z, hr16.z
811[00000200_00000000] (rpt2)nop
812[06820000_00000000] predt
813[46f000cf_2010100a] shr.b r51.w, c2.z, 16
814[465000d0_100a00c6] mull.u r52.x, r49.z, c2.z
815[46f000d1_201000c6] shr.b r52.y, r49.z, 16
816[465000cf_00cf00c6] mull.u r51.w, r49.z, r51.w
817[465000d1_00d1100a] mull.u r52.y, c2.z, r52.y
818[46d000cf_201000cf] shl.b r51.w, r51.w, 16
819[46d000d1_201000d1] shl.b r52.y, r52.y, 16
820[421000cf_00d000cf] add.u r51.w, r51.w, r52.x
821[421000d1_00cf00d1] add.u r52.y, r52.y, r51.w
822[46d00028_20010000] shl.b r10.x, r0.x, 1
823[202cc029_00000004] mov.u32u32 r10.y, c1.x
824[202cc02a_00000005] mov.u32u32 r10.z, c1.y
825[00000000_00000000] nop
826[42181828_002800d1] (ss)(nop3) add.u r10.x, r52.y, r10.x
827[00000200_00000000] (rpt2)nop
828[c0d65328_01800016] stg.a.u32 g[r10.y+(r10.x<<2)], r2.w, 1
829[07820000_00000000] prede
830[00000600_00000000] (rpt6)nop
831[438808f8_000800da] (nop3) and.b p0.x, hr54.z, hr2.x
832[00000200_00000000] (rpt2)nop
833[06820000_00000000] predt
834[46f000d2_2010100a] shr.b r52.z, c2.z, 16
835[465000d3_100a00c6] mull.u r52.w, r49.z, c2.z
836[465000d2_00d200c6] mull.u r52.z, r49.z, r52.z
837[46d000d2_201000d2] shl.b r52.z, r52.z, 16
838[46f000c6_201000c6] shr.b r49.z, r49.z, 16
839[421000d2_00d300d2] add.u r52.z, r52.z, r52.w
840[465000c6_00c6100a] mull.u r49.z, c2.z, r49.z
841[46d000c6_201000c6] shl.b r49.z, r49.z, 16
842[421000c6_00d200c6] add.u r49.z, r49.z, r52.z
843[421000c6_200100c6] add.u r49.z, r49.z, 1
844[46d0002b_20010000] shl.b r10.w, r0.x, 1
845[202cc02c_00000004] mov.u32u32 r11.x, c1.x
846[202cc02d_00000005] mov.u32u32 r11.y, c1.y
847[00000000_00000000] nop
848[4218182b_002b00c6] (ss)(nop3) add.u r10.w, r49.z, r10.w
849[00000200_00000000] (rpt2)nop
850[c0d6592b_0180000e] stg.a.u32 g[r11.x+(r10.w<<2)], r1.w, 1
851[07820000_00000000] prede
852[00000600_00000000] (rpt6)nop
853[438808f8_004200db] (nop3) and.b p0.x, hr54.w, hr16.z
854[00000200_00000000] (rpt2)nop
855[06820000_00000000] predt
856[46f000d4_2010100a] shr.b r53.x, c2.z, 16
857[465000d5_100a00c7] mull.u r53.y, r49.w, c2.z
858[46f000d6_201000c7] shr.b r53.z, r49.w, 16
859[465000d4_00d400c7] mull.u r53.x, r49.w, r53.x
860[465000d6_00d6100a] mull.u r53.z, c2.z, r53.z
861[46d000d4_201000d4] shl.b r53.x, r53.x, 16
862[46d000d6_201000d6] shl.b r53.z, r53.z, 16
863[421000d4_00d500d4] add.u r53.x, r53.x, r53.y
864[421000d6_00d400d6] add.u r53.z, r53.z, r53.x
865[46d0002e_20010000] shl.b r11.z, r0.x, 1
866[202cc02f_00000004] mov.u32u32 r11.w, c1.x
867[202cc030_00000005] mov.u32u32 r12.x, c1.y
868[00000000_00000000] nop
869[4218182e_002e00d6] (ss)(nop3) add.u r11.z, r53.z, r11.z
870[00000200_00000000] (rpt2)nop
871[c0d65f2e_01800014] stg.a.u32 g[r11.w+(r11.z<<2)], r2.z, 1
872[07820000_00000000] prede
873[00000600_00000000] (rpt6)nop
874[438808f8_000800db] (nop3) and.b p0.x, hr54.w, hr2.x
875[00000200_00000000] (rpt2)nop
876[06820000_00000000] predt
877[46f000d7_2010100a] shr.b r53.w, c2.z, 16
878[465000d8_100a00c7] mull.u r54.x, r49.w, c2.z
879[465000d7_00d700c7] mull.u r53.w, r49.w, r53.w
880[46d000d7_201000d7] shl.b r53.w, r53.w, 16
881[46f000c7_201000c7] shr.b r49.w, r49.w, 16
882[421000d7_00d800d7] add.u r53.w, r53.w, r54.x
883[465000c7_00c7100a] mull.u r49.w, c2.z, r49.w
884[46d000c7_201000c7] shl.b r49.w, r49.w, 16
885[421000c7_00d700c7] add.u r49.w, r49.w, r53.w
886[421000c7_200100c7] add.u r49.w, r49.w, 1
887[46d00031_20010000] shl.b r12.y, r0.x, 1
888[202cc032_00000004] mov.u32u32 r12.z, c1.x
889[202cc033_00000005] mov.u32u32 r12.w, c1.y
890[00000000_00000000] nop
891[42181831_003100c7] (ss)(nop3) add.u r12.y, r49.w, r12.y
892[00000200_00000000] (rpt2)nop
893[c0d66531_0180000c] stg.a.u32 g[r12.z+(r12.y<<2)], r1.z, 1
894[07820000_00000000] prede
895[00000600_00000000] (rpt6)nop
896[438808f8_004200dc] (nop3) and.b p0.x, hr55.x, hr16.z
897[00000200_00000000] (rpt2)nop
898[06820000_00000000] predt
899[46f000d9_2010100a] shr.b r54.y, c2.z, 16
900[465000da_100a00c8] mull.u r54.z, r50.x, c2.z
901[46f000db_201000c8] shr.b r54.w, r50.x, 16
902[465000d9_00d900c8] mull.u r54.y, r50.x, r54.y
903[465000db_00db100a] mull.u r54.w, c2.z, r54.w
904[46d000d9_201000d9] shl.b r54.y, r54.y, 16
905[46d000db_201000db] shl.b r54.w, r54.w, 16
906[421000d9_00da00d9] add.u r54.y, r54.y, r54.z
907[421000db_00d900db] add.u r54.w, r54.w, r54.y
908[46d00034_20010000] shl.b r13.x, r0.x, 1
909[202cc035_00000004] mov.u32u32 r13.y, c1.x
910[202cc036_00000005] mov.u32u32 r13.z, c1.y
911[00000000_00000000] nop
912[42181834_003400db] (ss)(nop3) add.u r13.x, r54.w, r13.x
913[00000200_00000000] (rpt2)nop
914[c0d66b34_01800012] stg.a.u32 g[r13.y+(r13.x<<2)], r2.y, 1
915[07820000_00000000] prede
916[00000600_00000000] (rpt6)nop
917[438808f8_000800dc] (nop3) and.b p0.x, hr55.x, hr2.x
918[00000200_00000000] (rpt2)nop
919[06820000_00000000] predt
920[46f000dc_2010100a] shr.b r55.x, c2.z, 16
921[465000dd_100a00c8] mull.u r55.y, r50.x, c2.z
922[465000dc_00dc00c8] mull.u r55.x, r50.x, r55.x
923[46d000dc_201000dc] shl.b r55.x, r55.x, 16
924[46f000c8_201000c8] shr.b r50.x, r50.x, 16
925[421000dc_00dd00dc] add.u r55.x, r55.x, r55.y
926[465000c8_00c8100a] mull.u r50.x, c2.z, r50.x
927[46d000c8_201000c8] shl.b r50.x, r50.x, 16
928[421000c8_00dc00c8] add.u r50.x, r50.x, r55.x
929[421000c8_200100c8] add.u r50.x, r50.x, 1
930[46d00000_20010000] shl.b r0.x, r0.x, 1
931[202cc037_00000004] mov.u32u32 r13.w, c1.x
932[202cc038_00000005] mov.u32u32 r14.x, c1.y
933[00000000_00000000] nop
934[42181800_000000c8] (ss)(nop3) add.u r0.x, r50.x, r0.x
935[00000200_00000000] (rpt2)nop
936[c0d66f00_0180000a] stg.a.u32 g[r13.w+(r0.x<<2)], r1.y, 1
937[07820000_00000000] prede
938[08000600_00000000] l938:
938[08000600_00000000] (jp)(rpt6)nop
939[03000000_00000000] end
940[00000000_00000000] nop
941[00000000_00000000] nop
942[00000000_00000000] nop
943[00000000_00000000] nop
