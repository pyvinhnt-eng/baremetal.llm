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
  9[46d000c1_200100c1] shl.b r48.y, r48.y, 1
 10[429340ca_100900c1] cmps.u.ge hr50.z, r48.y, c2.y
 11[20244003_00000006] mov.f32f32 r0.w, c1.z
 12[42101000_000000c0] (ss)add.u r0.x, r48.x, r0.x
 13[42ad00fa_200000ca] (nop2) cmps.s.ne p0.z, hr50.z, h(0)
 14[46d80804_20020000] (nop3) shl.b r1.x, r0.x, 2
 15[429b08f9_10080004] (nop3) cmps.u.ge p0.y, r1.x, c2.x
 16[00000200_00000000] (rpt2)nop
 17[00c04020_0000030c] brao p0.z, p0.y, #l797
 18[421000c6_200100c1] add.u r49.z, r48.y, 1
 19[204cc0c8_00000000] mov.u32u32 r50.x, 0
 20[42d000c7_101000c6] min.u r49.w, r49.z, c4.x
 21[42100000_00001011] add.u r0.x, c4.y, r0.x
 22[204cc005_00000000] mov.u32u32 r1.y, 0
 23[204cc00c_00000000] mov.u32u32 r3.x, 0
 24[204cc00b_00000000] mov.u32u32 r2.w, 0
 25[204cc00a_00000000] mov.u32u32 r2.z, 0
 26[204cc009_00000000] mov.u32u32 r2.y, 0
 27[204cc008_00000000] mov.u32u32 r2.x, 0
 28[204cc007_00000000] mov.u32u32 r1.w, 0
 29[204cc006_00000000] mov.u32u32 r1.z, 0
 30[429340d2_100600c8] l30:
 30[429340d2_100600c8] cmps.u.ge hr52.z, r50.x, c1.z
 31[42ad18f9_200000d2] (ss)(nop3) cmps.s.ne p0.y, hr52.z, h(0)
 32[00000200_00000000] (rpt2)nop
 33[00a00000_0000024a] br p0.y, #l619
 34[46f000ca_20101006] shr.b r50.z, c1.z, 16
 35[465000cb_100600c1] mull.u r50.w, r48.y, c1.z
 36[46f000cc_201000c1] shr.b r51.x, r48.y, 16
 37[465000ca_00ca00c1] mull.u r50.z, r48.y, r50.z
 38[465000cc_00cc1006] mull.u r51.x, c1.z, r51.x
 39[46d000ca_201000ca] shl.b r50.z, r50.z, 16
 40[46d000cc_201000cc] shl.b r51.x, r51.x, 16
 41[421000ca_00cb00ca] add.u r50.z, r50.z, r50.w
 42[421000cc_00ca00cc] add.u r51.x, r51.x, r50.z
 43[421000cc_00c800cc] add.u r51.x, r51.x, r50.x
 44[46f000cd_201000cc] shr.b r51.y, r51.x, 16
 45[465000cd_00cd2049] mull.u r51.y, 73, r51.y
 46[465000cc_204900cc] mull.u r51.x, r51.x, 73
 47[46d000cd_201000cd] shl.b r51.y, r51.y, 16
 48[421000cd_00cc00cd] add.u r51.y, r51.y, r51.x
 49[46f000ce_20101006] shr.b r51.z, c1.z, 16
 50[465000cf_100600c7] mull.u r51.w, r49.w, c1.z
 51[46f000d0_201000c7] shr.b r52.x, r49.w, 16
 52[465000ce_00ce00c7] mull.u r51.z, r49.w, r51.z
 53[465000d0_00d01006] mull.u r52.x, c1.z, r52.x
 54[46d000ce_201000ce] shl.b r51.z, r51.z, 16
 55[46d000d0_201000d0] shl.b r52.x, r52.x, 16
 56[421000ce_00cf00ce] add.u r51.z, r51.z, r51.w
 57[421000d0_00ce00d0] add.u r52.x, r52.x, r51.z
 58[421000d0_00c800d0] add.u r52.x, r52.x, r50.x
 59[204cc0de_00000000] mov.u32u32 r55.z, 0
 60[202cc00e_00000002] mov.u32u32 r3.z, c0.z
 61[202cc00f_00000003] mov.u32u32 r3.w, c0.w
 62[4650000d_10060000] mull.u r3.y, r0.x, c1.z
 63[202cc010_00000000] mov.u32u32 r4.x, c0.x
 64[6181800d_000d0000] madsh.m16 r3.y, r0.x, r0.w, r3.y
 65[202cc011_00000001] mov.u32u32 r4.y, c0.y
 66[42101013_204100cd] (ss)add.u r4.w, r51.y, 65
 67[42100014_204500cd] add.u r5.x, r51.y, 69
 68[200cc015_000000cd] mov.u32u32 r5.y, r51.y
 69[421000cd_200100cd] add.u r51.y, r51.y, 1
 70[6180000d_000d1006] madsh.m16 r3.y, c1.z, r0.x, r3.y
 71[204cc02f_00000000] mov.u32u32 r11.w, 0
 72[204cc036_00000000] mov.u32u32 r13.z, 0
 73[204cc035_00000000] mov.u32u32 r13.y, 0
 74[c0060016_04c38027] ldg.a.u32 r5.z, g[r3.z+(r4.w<<2)], 4
 75[4210000d_00c8000d] add.u r3.y, r3.y, r50.x
 76[c006001a_04c38029] ldg.a.u32 r6.z, g[r3.z+(r5.x<<2)], 4
 77[204cc034_00000000] mov.u32u32 r13.x, 0
 78[c006001e_01c3802b] ldg.a.u32 r7.z, g[r3.z+(r5.y<<2)], 1
 79[204cc033_00000000] mov.u32u32 r12.w, 0
 80[204cc032_00000000] mov.u32u32 r12.z, 0
 81[204cc031_00000000] mov.u32u32 r12.y, 0
 82[204cc030_00000000] mov.u32u32 r12.x, 0
 83[46d00012_2002000d] shl.b r4.z, r3.y, 2
 84[300cc0d1_00000016] (sy)mov.u32u32 r52.y, r5.z
 85[200cc0d2_00000017] mov.u32u32 r52.z, r5.w
 86[200cc0d3_00000018] mov.u32u32 r52.w, r6.x
 87[200cc0d4_00000019] mov.u32u32 r53.x, r6.y
 88[200cc0d5_0000001a] mov.u32u32 r53.y, r6.z
 89[200cc0d6_0000001b] mov.u32u32 r53.z, r6.w
 90[200cc0d7_0000001c] mov.u32u32 r53.w, r7.x
 91[200cc0d8_0000001d] mov.u32u32 r54.x, r7.y
 92[46d010d9_201000d1] (ss)shl.b r54.y, r52.y, 16
 93[471000c2_201000d1] ashr.b r48.z, r52.y, 16
 94[46d000da_201000d2] shl.b r54.z, r52.z, 16
 95[471009c9_201000d9] (rpt1)ashr.b r50.y, (r)r54.y, 16
 96[421000c9_00c200c9] add.u r50.y, r50.y, r48.z
 97[421000c9_00ca00c9] add.u r50.y, r50.y, r50.z
 98[46f000ca_201000d0] shr.b r50.z, r52.x, 16
 99[465000ca_00ca2049] mull.u r50.z, 73, r50.z
100[465000d0_204900d0] mull.u r52.x, r52.x, 73
101[46d000ca_201000ca] shl.b r50.z, r50.z, 16
102[421000ca_00d000ca] add.u r50.z, r50.z, r52.x
103[471000c3_201000d2] ashr.b r48.w, r52.z, 16
104[46d000db_201000d3] shl.b r54.w, r52.w, 16
105[471000c4_201000d3] ashr.b r49.x, r52.w, 16
106[46d000dc_201000d4] shl.b r55.x, r53.x, 16
107[471000c5_201000d4] ashr.b r49.y, r53.x, 16
108[46d000d1_201000d5] shl.b r52.y, r53.y, 16
109[471000d9_201000d5] ashr.b r54.y, r53.y, 16
110[421000c9_00c300c9] add.u r50.y, r50.y, r48.w
111[46d000d2_201000d6] shl.b r52.z, r53.z, 16
112[471000cb_201000db] ashr.b r50.w, r54.w, 16
113[46d000d3_201000d7] shl.b r52.w, r53.w, 16
114[471000cc_201000dc] ashr.b r51.x, r55.x, 16
115[46d000d4_201000d8] shl.b r53.x, r54.x, 16
116[471009c2_201000d1] (rpt1)ashr.b r48.z, (r)r52.y, 16
117[421000c9_00cb00c9] add.u r50.y, r50.y, r50.w
118[421000c9_00c400c9] add.u r50.y, r50.y, r49.x
119[421000c9_00cc00c9] add.u r50.y, r50.y, r51.x
120[471000c4_201000d3] ashr.b r49.x, r52.w, 16
121[421000c9_00c500c9] add.u r50.y, r50.y, r49.y
122[471000c5_201000d4] ashr.b r49.y, r53.x, 16
123[47100ada_201000d6] (rpt2)ashr.b r54.z, (r)r53.z, 16
124[421000c9_00c200c9] add.u r50.y, r50.y, r48.z
125[421000c9_00d900c9] add.u r50.y, r50.y, r54.y
126[421000c9_00c300c9] add.u r50.y, r50.y, r48.w
127[421000c9_00da00c9] add.u r50.y, r50.y, r54.z
128[421000c9_00c400c9] add.u r50.y, r50.y, r49.x
129[421000c9_00db00c9] add.u r50.y, r50.y, r54.w
130[421000c9_00c500c9] add.u r50.y, r50.y, r49.y
131[421000c9_00dc00c9] add.u r50.y, r50.y, r55.x
132[4210101f_204100ca] (ss)add.u r7.w, r50.z, 65
133[42100020_204500ca] add.u r8.x, r50.z, 69
134[200cc021_000000ca] mov.u32u32 r8.y, r50.z
135[421808ca_200100ca] (nop3) add.u r50.z, r50.z, 1
136[00000000_00000000] nop
137[c0060022_04c3803f] ldg.a.u32 r8.z, g[r3.z+(r7.w<<2)], 4
138[00000000_00000000] nop
139[c0060026_04c38041] ldg.a.u32 r9.z, g[r3.z+(r8.x<<2)], 4
140[00000000_00000000] nop
141[c006002a_01c38043] ldg.a.u32 r10.z, g[r3.z+(r8.y<<2)], 1
142[c006002b_04c4201b] ldg.a.u32 r10.w, g[r4.x+(r3.y<<4)], 4
143[300cc0ce_00000022] (sy)mov.u32u32 r51.z, r8.z
144[200cc0cf_00000023] mov.u32u32 r51.w, r8.w
145[200cc0d0_00000024] mov.u32u32 r52.x, r9.x
146[200cc0d1_00000025] mov.u32u32 r52.y, r9.y
147[200cc0d2_00000026] mov.u32u32 r52.z, r9.z
148[200cc0d3_00000027] mov.u32u32 r52.w, r9.w
149[200cc0d4_00000028] mov.u32u32 r53.x, r10.x
150[200cc0d5_00000029] mov.u32u32 r53.y, r10.y
151[46d010d6_201000ce] (ss)shl.b r53.z, r51.z, 16
152[471000da_201000ce] ashr.b r54.z, r51.z, 16
153[46d000d7_201000cf] shl.b r53.w, r51.w, 16
154[471000db_201000cf] ashr.b r54.w, r51.w, 16
155[46d000d8_201000d0] shl.b r54.x, r52.x, 16
156[471000dc_201000d0] ashr.b r55.x, r52.x, 16
157[46d000d9_201000d1] shl.b r54.y, r52.y, 16
158[471000dd_201000d1] ashr.b r55.y, r52.y, 16
159[471000c2_201000d6] ashr.b r48.z, r53.z, 16
160[46d000ce_201000d2] shl.b r51.z, r52.z, 16
161[471000c3_201000d7] ashr.b r48.w, r53.w, 16
162[46d000cf_201000d3] shl.b r51.w, r52.w, 16
163[471000c4_201000d8] ashr.b r49.x, r54.x, 16
164[46d000d0_201000d4] shl.b r52.x, r53.x, 16
165[471000c5_201000d9] ashr.b r49.y, r54.y, 16
166[46d000d1_201000d5] shl.b r52.y, r53.y, 16
167[421000c2_00da00c2] add.u r48.z, r48.z, r54.z
168[47100bd6_201000d2] (rpt3)ashr.b r53.z, (r)r52.z, 16
169[421000c2_00c300c2] add.u r48.z, r48.z, r48.w
170[471000da_201000ce] ashr.b r54.z, r51.z, 16
171[421000c2_00db00c2] add.u r48.z, r48.z, r54.w
172[421000c2_00c400c2] add.u r48.z, r48.z, r49.x
173[471000db_201000cf] ashr.b r54.w, r51.w, 16
174[421000c2_00dc00c2] add.u r48.z, r48.z, r55.x
175[421000c2_00c500c2] add.u r48.z, r48.z, r49.y
176[471000dc_201000d0] ashr.b r55.x, r52.x, 16
177[421000c2_00dd00c2] add.u r48.z, r48.z, r55.y
178[421000c2_00da00c2] add.u r48.z, r48.z, r54.z
179[471000dd_201000d1] ashr.b r55.y, r52.y, 16
180[421000c2_00d600c2] add.u r48.z, r48.z, r53.z
181[421000c2_00db00c2] add.u r48.z, r48.z, r54.w
182[421000c2_00d700c2] add.u r48.z, r48.z, r53.w
183[421000c2_00dc00c2] add.u r48.z, r48.z, r55.x
184[421000c2_00d800c2] add.u r48.z, r48.z, r54.x
185[421000c2_00dd00c2] add.u r48.z, r48.z, r55.y
186[421000c2_00d900c2] add.u r48.z, r48.z, r54.y
187[46d000df_200400de] l187:
187[46d000df_200400de] shl.b r55.w, r55.z, 4
188[421000c0_00df00cd] add.u r48.x, r51.y, r55.w
189[421000c3_00df00ca] add.u r48.w, r50.z, r55.w
190[421000ce_200400df] add.u r51.z, r55.w, 4
191[421000d1_00ce00cd] add.u r52.y, r51.y, r51.z
192[421000d4_00ce00ca] add.u r53.x, r50.z, r51.z
193[421000cf_200800df] add.u r51.w, r55.w, 8
194[421000d2_00cf00cd] add.u r52.z, r51.y, r51.w
195[421000d5_00cf00ca] add.u r53.y, r50.z, r51.w
196[421000d0_200c00df] add.u r52.x, r55.w, 12
197[421000d3_00d000cd] add.u r52.w, r51.y, r52.x
198[421000d6_00d000ca] add.u r53.z, r50.z, r52.x
199[202cc037_00000002] mov.u32u32 r13.w, c0.z
200[202cc038_00000003] mov.u32u32 r14.x, c0.w
201[4210003a_00de0012] add.u r14.z, r4.z, r55.z
202[421000de_200100de] add.u r55.z, r55.z, 1
203[204cc03c_00000000] mov.u32u32 r15.x, 0
204[204cc048_00000000] mov.u32u32 r18.x, 0
205[204cc042_00000000] mov.u32u32 r16.z, 0
206[46d0003b_2002003a] shl.b r14.w, r14.z, 2
207[204cc050_00000000] mov.u32u32 r20.x, 0
208[204cc039_03030303] mov.u32u32 r14.y, 0x3030303
209[200cd04d_000000c0] (ss)mov.u32u32 r19.y, r48.x
210[200cc04e_000000c3] mov.u32u32 r19.z, r48.w
211[200cc059_000000d1] mov.u32u32 r22.y, r52.y
212[42100047_2002003b] add.u r17.w, r14.w, 2
213[a0003f3d_00000077] isam.1d (u32)(xyzw)r15.y, r14.w, s#0, t#0
214[42100041_2001003b] add.u r16.y, r14.w, 1
215[4210004f_2003003b] add.u r19.w, r14.w, 3
216[200cc05a_000000d4] mov.u32u32 r22.z, r53.x
217[c0060055_04cdc09b] ldg.a.u32 r21.y, g[r13.w+(r19.y<<2)], 4
218[200cc05b_000000d2] mov.u32u32 r22.w, r52.z
219[c006005f_04cdc09d] ldg.a.u32 r23.w, g[r13.w+(r19.z<<2)], 4
220[200cc05c_000000d5] mov.u32u32 r23.x, r53.y
221[c006007b_04cdc0b3] ldg.a.u32 r30.w, g[r13.w+(r22.y<<2)], 4
222[200cc05d_000000d3] mov.u32u32 r23.y, r52.w
223[a0003f49_0000008f] isam.1d (u32)(xyzw)r18.y, r17.w, s#0, t#0
224[200cc05e_000000d6] mov.u32u32 r23.z, r53.z
225[a0003f43_00000083] isam.1d (u32)(xyzw)r16.w, r16.y, s#0, t#0
226[429300f9_200400de] cmps.u.ge p0.y, r55.z, 4
227[a0003f51_0000009f] isam.1d (u32)(xyzw)r20.y, r19.w, s#0, t#0
228[53900063_1020003d] (sy)and.b r24.w, r15.y, c8.x
229[4390006f_10200049] and.b r27.w, r18.y, c8.x
230[641e8467_00393002] shrm r25.w, 2, r15.y, r14.y
231[200cc002_00000055] mov.u32u32 r0.z, r21.y
232[66b18036_00366055] dp2acc.mixed.low r13.z, r21.y, r24.w, r13.z
233[66b78034_00346055] dp2acc.mixed.low r13.x, r21.y, r27.w, r13.x
234[64248473_00393002] shrm r28.w, 2, r18.y, r14.y
235[43900069_10200043] and.b r26.y, r16.w, c8.x
236[66b18036_40366055] dp2acc.mixed.high r13.z, r21.y, r24.w, r13.z
237[66b78034_40346055] dp2acc.mixed.high r13.x, r21.y, r27.w, r13.x
238[641e8468_00393004] shrm r26.x, 4, r15.y, r14.y
239[66b48035_00356002] dp2acc.mixed.low r13.y, r0.z, r26.y, r13.y
240[66b38036_00366056] dp2acc.mixed.low r13.z, r21.z, r25.w, r13.z
241[66b98034_00346056] dp2acc.mixed.low r13.x, r21.z, r28.w, r13.x
242[200cc002_0000005f] mov.u32u32 r0.z, r23.w
243[64248474_00393004] shrm r29.x, 4, r18.y, r14.y
244[66b38036_40366056] dp2acc.mixed.high r13.z, r21.z, r25.w, r13.z
245[66b98034_40346056] dp2acc.mixed.high r13.x, r21.z, r28.w, r13.x
246[66b48031_00316002] dp2acc.mixed.low r12.y, r0.z, r26.y, r12.y
247[200cc002_00000055] mov.u32u32 r0.z, r21.y
248[66b40036_00366057] dp2acc.mixed.low r13.z, r21.w, r26.x, r13.z
249[6421846d_00393002] shrm r27.y, 2, r16.w, r14.y
250[641e843d_00393006] shrm r15.y, 6, r15.y, r14.y
251[66ba0034_00346057] dp2acc.mixed.low r13.x, r21.w, r29.x, r13.x
252[66b48035_40356002] dp2acc.mixed.high r13.y, r0.z, r26.y, r13.y
253[66b40036_40366057] dp2acc.mixed.high r13.z, r21.w, r26.x, r13.z
254[64248449_00393006] shrm r18.y, 6, r18.y, r14.y
255[66ba0034_40346057] dp2acc.mixed.high r13.x, r21.w, r29.x, r13.x
256[66b68035_00356056] dp2acc.mixed.low r13.y, r21.z, r27.y, r13.y
257[669e8036_00366058] dp2acc.mixed.low r13.z, r22.x, r15.y, r13.z
258[43900064_1020003e] and.b r25.x, r15.z, c8.x
259[6421846e_00393004] shrm r27.z, 4, r16.w, r14.y
260[66a48034_00346058] dp2acc.mixed.low r13.x, r22.x, r18.y, r13.x
261[66b68035_40356056] dp2acc.mixed.high r13.y, r21.z, r27.y, r13.y
262[669e8036_40366058] dp2acc.mixed.high r13.z, r22.x, r15.y, r13.z
263[43900070_1020004a] and.b r28.x, r18.z, c8.x
264[200cc002_0000005f] mov.u32u32 r0.z, r23.w
265[66a48034_40346058] dp2acc.mixed.high r13.x, r22.x, r18.y, r13.x
266[66b70035_00356057] dp2acc.mixed.low r13.y, r21.w, r27.z, r13.y
267[66b20036_0036607b] dp2acc.mixed.low r13.z, r30.w, r25.x, r13.z
268[641f047f_00393002] shrm r31.w, 2, r15.z, r14.y
269[43900075_10200051] and.b r29.y, r20.y, c8.x
270[64218443_00393006] shrm r16.w, 6, r16.w, r14.y
271[66b48069_40316002] dp2acc.mixed.high r26.y, r0.z, r26.y, r12.y
272[66b80034_0034607b] dp2acc.mixed.low r13.x, r30.w, r28.x, r13.x
273[66b70035_40356057] dp2acc.mixed.high r13.y, r21.w, r27.z, r13.y
274[66b20036_4036607b] dp2acc.mixed.high r13.z, r30.w, r25.x, r13.z
275[200cc002_00000055] mov.u32u32 r0.z, r21.y
276[200cc025_0000007c] mov.u32u32 r9.y, r31.x
277[6425040e_00393002] shrm r3.z, 2, r18.z, r14.y
278[66b80034_4034607b] dp2acc.mixed.high r13.x, r30.w, r28.x, r13.x
279[66a18035_00356058] dp2acc.mixed.low r13.y, r22.x, r16.w, r13.y
280[66bf8036_0036607c] dp2acc.mixed.low r13.z, r31.x, r31.w, r13.z
281[66ba8033_00336002] dp2acc.mixed.low r12.w, r0.z, r29.y, r12.w
282[200cc002_00000055] mov.u32u32 r0.z, r21.y
283[641f0401_00393004] shrm r0.y, 4, r15.z, r14.y
284[4390006a_10200044] and.b r26.z, r17.x, c8.x
285[66870034_00346025] dp2acc.mixed.low r13.x, r9.y, r3.z, r13.x
286[66a18035_40356058] dp2acc.mixed.high r13.y, r22.x, r16.w, r13.y
287[66bf8036_4036607c] dp2acc.mixed.high r13.z, r31.x, r31.w, r13.z
288[66ba8055_40336002] dp2acc.mixed.high r21.y, r0.z, r29.y, r12.w
289[200cc025_0000007c] mov.u32u32 r9.y, r31.x
290[200cc002_0000005f] mov.u32u32 r0.z, r23.w
291[6425040f_00393004] shrm r3.w, 4, r18.z, r14.y
292[66b18032_0032605f] dp2acc.mixed.low r12.z, r23.w, r24.w, r12.z
293[66b78030_0030605f] dp2acc.mixed.low r12.x, r23.w, r27.w, r12.x
294[66b50035_0035607b] dp2acc.mixed.low r13.y, r30.w, r26.z, r13.y
295[66808036_0036607d] dp2acc.mixed.low r13.z, r31.y, r0.y, r13.z
296[66870034_40346025] dp2acc.mixed.high r13.x, r9.y, r3.z, r13.x
297[66ba802f_002f6002] dp2acc.mixed.low r11.w, r0.z, r29.y, r11.w
298[200cc002_0000005f] mov.u32u32 r0.z, r23.w
299[641f043e_00393006] shrm r15.z, 6, r15.z, r14.y
300[66b18063_4032605f] dp2acc.mixed.high r24.w, r23.w, r24.w, r12.z
301[66b7806f_4030605f] dp2acc.mixed.high r27.w, r23.w, r27.w, r12.x
302[66b50035_4035607b] dp2acc.mixed.high r13.y, r30.w, r26.z, r13.y
303[66808036_4036607d] dp2acc.mixed.high r13.z, r31.y, r0.y, r13.z
304[66878034_0034607d] dp2acc.mixed.low r13.x, r31.y, r3.w, r13.x
305[200cc025_0000007e] mov.u32u32 r9.y, r31.z
306[66ba805f_402f6002] dp2acc.mixed.high r23.w, r0.z, r29.y, r11.w
307[64220402_00393002] shrm r0.z, 2, r17.x, r14.y
308[6425044a_00393006] shrm r18.z, 6, r18.z, r14.y
309[66878034_4034607d] dp2acc.mixed.high r13.x, r31.y, r3.w, r13.x
310[669f0036_00366025] dp2acc.mixed.low r13.z, r9.y, r15.z, r13.z
311[66810035_0035607c] dp2acc.mixed.low r13.y, r31.x, r0.z, r13.y
312[200cc025_0000007e] mov.u32u32 r9.y, r31.z
313[200cc024_0000007d] mov.u32u32 r9.x, r31.y
314[6422040d_00393004] shrm r3.y, 4, r17.x, r14.y
315[66810035_4035607c] dp2acc.mixed.high r13.y, r31.x, r0.z, r13.y
316[66a50034_00346025] dp2acc.mixed.low r13.x, r9.y, r18.z, r13.x
317[200cc025_0000007e] mov.u32u32 r9.y, r31.z
318[43900065_1020003f] and.b r25.y, r15.w, c8.x
319[66868035_00356024] dp2acc.mixed.low r13.y, r9.x, r3.y, r13.y
320[200cc024_0000007d] mov.u32u32 r9.x, r31.y
321[669f0036_40366025] dp2acc.mixed.high r13.z, r9.y, r15.z, r13.z
322[200cc025_0000007e] mov.u32u32 r9.y, r31.z
323[641f8413_00393002] shrm r4.w, 2, r15.w, r14.y
324[66868035_40356024] dp2acc.mixed.high r13.y, r9.x, r3.y, r13.y
325[641f8414_00393004] shrm r5.x, 4, r15.w, r14.y
326[66a50034_40346025] dp2acc.mixed.high r13.x, r9.y, r18.z, r13.x
327[c0060024_04cdc0b5] ldg.a.u32 r9.x, g[r13.w+(r22.z<<2)], 4
328[c006002f_04cdc0b7] ldg.a.u32 r11.w, g[r13.w+(r22.w<<2)], 4
329[43900066_10200040] and.b r25.z, r16.x, c8.x
330[6420041b_00393002] shrm r6.w, 2, r16.x, r14.y
331[6420041c_00393004] shrm r7.x, 4, r16.x, r14.y
332[43900071_1020004b] and.b r28.y, r18.w, c8.x
333[64258417_00393002] shrm r5.w, 2, r18.w, r14.y
334[64258418_00393004] shrm r6.x, 4, r18.w, r14.y
335[43900072_1020004c] and.b r28.z, r19.x, c8.x
336[64260420_00393002] shrm r8.x, 2, r19.x, r14.y
337[64260421_00393004] shrm r8.y, 4, r19.x, r14.y
338[4390006b_10200045] and.b r26.w, r17.y, c8.x
339[64228415_00393002] shrm r5.y, 2, r17.y, r14.y
340[64228416_00393004] shrm r5.z, 4, r17.y, r14.y
341[4390006c_10200046] and.b r27.x, r17.z, c8.x
342[6423041d_00393002] shrm r7.y, 2, r17.z, r14.y
343[6423041f_00393004] shrm r7.w, 4, r17.z, r14.y
344[64288479_00393002] shrm r30.y, 2, r20.y, r14.y
345[6428847a_00393004] shrm r30.z, 4, r20.y, r14.y
346[43900076_10200052] and.b r29.z, r20.z, c8.x
347[64290410_00393002] shrm r4.x, 2, r20.z, r14.y
348[64290411_00393004] shrm r4.y, 4, r20.z, r14.y
349[43900077_10200053] and.b r29.w, r20.w, c8.x
350[64298419_00393002] shrm r6.y, 2, r20.w, r14.y
351[6429841a_00393004] shrm r6.z, 4, r20.w, r14.y
352[43900078_10200054] and.b r30.x, r21.x, c8.x
353[642a0422_00393002] shrm r8.z, 2, r21.x, r14.y
354[642a0423_00393004] shrm r8.w, 4, r21.x, r14.y
355[64220444_00393006] shrm r17.x, 6, r17.x, r14.y
356[641f843f_00393006] shrm r15.w, 6, r15.w, r14.y
357[64200440_00393006] shrm r16.x, 6, r16.x, r14.y
358[6425844b_00393006] shrm r18.w, 6, r18.w, r14.y
359[6426044c_00393006] shrm r19.x, 6, r19.x, r14.y
360[64228445_00393006] shrm r17.y, 6, r17.y, r14.y
361[64230446_00393006] shrm r17.z, 6, r17.z, r14.y
362[64288451_00393006] shrm r20.y, 6, r20.y, r14.y
363[64290452_00393006] shrm r20.z, 6, r20.z, r14.y
364[64298453_00393006] shrm r20.w, 6, r20.w, r14.y
365[642a0454_00393006] shrm r21.x, 6, r21.x, r14.y
366[c0060039_04cdc0b9] ldg.a.u32 r14.y, g[r13.w+(r23.x<<2)], 4
367[66b68069_00696060] dp2acc.mixed.low r26.y, r24.x, r27.y, r26.y
368[66b9806f_006f6060] dp2acc.mixed.low r27.w, r24.x, r28.w, r27.w
369[66a20035_0035607e] dp2acc.mixed.low r13.y, r31.z, r17.x, r13.y
370[66b38063_00636060] dp2acc.mixed.low r24.w, r24.x, r25.w, r24.w
371[66b6806d_40696060] dp2acc.mixed.high r27.y, r24.x, r27.y, r26.y
372[66b98073_406f6060] dp2acc.mixed.high r28.w, r24.x, r28.w, r27.w
373[66a20035_4035607e] dp2acc.mixed.high r13.y, r31.z, r17.x, r13.y
374[66bc8055_00556056] dp2acc.mixed.low r21.y, r21.z, r30.y, r21.y
375[66b7006d_006d6061] dp2acc.mixed.low r27.y, r24.y, r27.z, r27.y
376[66ba0073_00736061] dp2acc.mixed.low r28.w, r24.y, r29.x, r28.w
377[66bc805f_005f6060] dp2acc.mixed.low r23.w, r24.x, r30.y, r23.w
378[66b38067_40636060] dp2acc.mixed.high r25.w, r24.x, r25.w, r24.w
379[66b7006e_406d6061] dp2acc.mixed.high r27.z, r24.y, r27.z, r27.y
380[66ba0074_40736061] dp2acc.mixed.high r29.x, r24.y, r29.x, r28.w
381[66bc8056_40556056] dp2acc.mixed.high r21.z, r21.z, r30.y, r21.y
382[66bc8060_405f6060] dp2acc.mixed.high r24.x, r24.x, r30.y, r23.w
383[66a1806e_006e6062] dp2acc.mixed.low r27.z, r24.z, r16.w, r27.z
384[66a48074_00746062] dp2acc.mixed.low r29.x, r24.z, r18.y, r29.x
385[66b40067_00676061] dp2acc.mixed.low r25.w, r24.y, r26.x, r25.w
386[66bd0056_00566057] dp2acc.mixed.low r21.z, r21.w, r30.z, r21.z
387[66a18043_406e6062] dp2acc.mixed.high r16.w, r24.z, r16.w, r27.z
388[66a48049_40746062] dp2acc.mixed.high r18.y, r24.z, r18.y, r29.x
389[66bd0060_00606061] dp2acc.mixed.low r24.x, r24.y, r30.z, r24.x
390[66b40068_40676061] dp2acc.mixed.high r26.x, r24.y, r26.x, r25.w
391[66bd0857_40566057] (nop1) dp2acc.mixed.high r21.w, r21.w, r30.z, r21.z
392[66bd0061_40606061] dp2acc.mixed.high r24.y, r24.y, r30.z, r24.x
393[669e8068_00686062] dp2acc.mixed.low r26.x, r24.z, r15.y, r26.x
394[66a88857_00576058] (nop1) dp2acc.mixed.low r21.w, r22.x, r20.y, r21.w
395[66a88061_00616062] dp2acc.mixed.low r24.y, r24.z, r20.y, r24.y
396[669e803d_40686062] dp2acc.mixed.high r15.y, r24.z, r15.y, r26.x
397[66a88858_40576058] (nop1) dp2acc.mixed.high r22.x, r22.x, r20.y, r21.w
398[66a88862_40616062] (nop1) dp2acc.mixed.high r24.z, r24.z, r20.y, r24.y
399[66bb0858_0058e07b] (nop3) dp2acc.mixed.low r22.x, r30.w, r29.z, r22.x
400[66bb087b_4058e07b] (nop3) dp2acc.mixed.high r30.w, r30.w, r29.z, r22.x
401[6688087b_007be07c] (nop3) dp2acc.mixed.low r30.w, r31.x, r4.x, r30.w
402[6688087c_407be07c] (nop3) dp2acc.mixed.high r31.x, r31.x, r4.x, r30.w
403[6688887c_007ce07d] (nop3) dp2acc.mixed.low r31.x, r31.y, r4.y, r31.x
404[6688887d_407ce07d] (nop3) dp2acc.mixed.high r31.y, r31.y, r4.y, r31.x
405[66a9087d_007de07e] (nop3) dp2acc.mixed.low r31.y, r31.z, r20.z, r31.y
406[66a9007e_407d607e] dp2acc.mixed.high r31.z, r31.z, r20.z, r31.y
407[76b50043_00436024] (sy)dp2acc.mixed.low r16.w, r9.x, r26.z, r16.w
408[66b80049_00496024] dp2acc.mixed.low r18.y, r9.x, r28.x, r18.y
409[66b88034_0034602f] dp2acc.mixed.low r13.x, r11.w, r28.y, r13.x
410[200cc029_00000024] mov.u32u32 r10.y, r9.x
411[66b5006a_40436024] dp2acc.mixed.high r26.z, r9.x, r26.z, r16.w
412[66b80070_40496024] dp2acc.mixed.high r28.x, r9.x, r28.x, r18.y
413[66b88034_4034602f] dp2acc.mixed.high r13.x, r11.w, r28.y, r13.x
414[66b28036_0036602f] dp2acc.mixed.low r13.z, r11.w, r25.y, r13.z
415[6681006a_006a6025] dp2acc.mixed.low r26.z, r9.y, r0.z, r26.z
416[66870070_00706025] dp2acc.mixed.low r28.x, r9.y, r3.z, r28.x
417[66b2003d_003d6024] dp2acc.mixed.low r15.y, r9.x, r25.x, r15.y
418[66bb0062_00626029] dp2acc.mixed.low r24.z, r10.y, r29.z, r24.z
419[66810002_406a6025] dp2acc.mixed.high r0.z, r9.y, r0.z, r26.z
420[6687000e_40706025] dp2acc.mixed.high r3.z, r9.y, r3.z, r28.x
421[200cc029_00000024] mov.u32u32 r10.y, r9.x
422[66b28036_4036602f] dp2acc.mixed.high r13.z, r11.w, r25.y, r13.z
423[66868002_00026026] dp2acc.mixed.low r0.z, r9.z, r3.y, r0.z
424[6687800e_000e6026] dp2acc.mixed.low r3.z, r9.z, r3.w, r3.z
425[66b20064_403d6024] dp2acc.mixed.high r25.x, r9.x, r25.x, r15.y
426[66bb0024_40626029] dp2acc.mixed.high r9.x, r10.y, r29.z, r24.z
427[6686800d_40026026] dp2acc.mixed.high r3.y, r9.z, r3.y, r0.z
428[200cc002_0000002f] mov.u32u32 r0.z, r11.w
429[6687800f_400e6026] dp2acc.mixed.high r3.w, r9.z, r3.w, r3.z
430[66898036_00366030] dp2acc.mixed.low r13.z, r12.x, r4.w, r13.z
431[66a2000d_000d6027] dp2acc.mixed.low r3.y, r9.w, r17.x, r3.y
432[66b58035_00356002] dp2acc.mixed.low r13.y, r0.z, r26.w, r13.y
433[200cc002_0000002f] mov.u32u32 r0.z, r11.w
434[66a5000f_000f6027] dp2acc.mixed.low r3.w, r9.w, r18.z, r3.w
435[66a20044_400d6027] dp2acc.mixed.high r17.x, r9.w, r17.x, r3.y
436[66bf8064_00646025] dp2acc.mixed.low r25.x, r9.y, r31.w, r25.x
437[66b58035_40356002] dp2acc.mixed.high r13.y, r0.z, r26.w, r13.y
438[66a5004a_400f6027] dp2acc.mixed.high r18.z, r9.w, r18.z, r3.w
439[66b58044_00446039] dp2acc.mixed.low r17.x, r14.y, r26.w, r17.x
440[66880024_00246025] dp2acc.mixed.low r9.x, r9.y, r4.x, r9.x
441[668b8034_00346030] dp2acc.mixed.low r13.x, r12.x, r5.w, r13.x
442[66b8804a_004a6039] dp2acc.mixed.low r18.z, r14.y, r28.y, r18.z
443[66b5806b_40446039] dp2acc.mixed.high r26.w, r14.y, r26.w, r17.x
444[c0060041_04cdc0bb] ldg.a.u32 r16.y, g[r13.w+(r23.y<<2)], 4
445[66898036_40366030] dp2acc.mixed.high r13.z, r12.x, r4.w, r13.z
446[66bf807f_40646025] dp2acc.mixed.high r31.w, r9.y, r31.w, r25.x
447[66b88071_404a6039] dp2acc.mixed.high r28.y, r14.y, r28.y, r18.z
448[c0060047_04cdc0bd] ldg.a.u32 r17.w, g[r13.w+(r23.z<<2)], 4
449[66880025_40246025] dp2acc.mixed.high r9.y, r9.y, r4.x, r9.x
450[668b8034_40346030] dp2acc.mixed.high r13.x, r12.x, r5.w, r13.x
451[668a0036_00366031] dp2acc.mixed.low r13.z, r12.y, r5.x, r13.z
452[6680807f_007f6026] dp2acc.mixed.low r31.w, r9.z, r0.y, r31.w
453[66888025_00256026] dp2acc.mixed.low r9.y, r9.z, r4.y, r9.y
454[668c0034_00346031] dp2acc.mixed.low r13.x, r12.y, r6.x, r13.x
455[668a0036_40366031] dp2acc.mixed.high r13.z, r12.y, r5.x, r13.z
456[66808001_407f6026] dp2acc.mixed.high r0.y, r9.z, r0.y, r31.w
457[66888026_40256026] dp2acc.mixed.high r9.z, r9.z, r4.y, r9.y
458[668c0034_40346031] dp2acc.mixed.high r13.x, r12.y, r6.x, r13.x
459[669f8036_00366032] dp2acc.mixed.low r13.z, r12.z, r15.w, r13.z
460[669f0001_00016027] dp2acc.mixed.low r0.y, r9.w, r15.z, r0.y
461[66a90026_00266027] dp2acc.mixed.low r9.z, r9.w, r20.z, r9.z
462[200cc002_00000039] mov.u32u32 r0.z, r14.y
463[66a58034_00346032] dp2acc.mixed.low r13.x, r12.z, r18.w, r13.x
464[669f8036_40366032] dp2acc.mixed.high r13.z, r12.z, r15.w, r13.z
465[669f003e_40016027] dp2acc.mixed.high r15.z, r9.w, r15.z, r0.y
466[66a90027_40266027] dp2acc.mixed.high r9.w, r9.w, r20.z, r9.z
467[66bb807e_007e602f] dp2acc.mixed.low r31.z, r11.w, r29.w, r31.z
468[668a8035_00356030] dp2acc.mixed.low r13.y, r12.x, r5.y, r13.y
469[66a58034_40346032] dp2acc.mixed.high r13.x, r12.z, r18.w, r13.x
470[66b2803e_003e6039] dp2acc.mixed.low r15.z, r14.y, r25.y, r15.z
471[66bb8027_00276002] dp2acc.mixed.low r9.w, r0.z, r29.w, r9.w
472[200cc002_00000039] mov.u32u32 r0.z, r14.y
473[66bb802f_407e602f] dp2acc.mixed.high r11.w, r11.w, r29.w, r31.z
474[668a8035_40356030] dp2acc.mixed.high r13.y, r12.x, r5.y, r13.y
475[66b28065_403e6039] dp2acc.mixed.high r25.y, r14.y, r25.y, r15.z
476[66bb8039_40276002] dp2acc.mixed.high r14.y, r0.z, r29.w, r9.w
477[668a806b_006b603a] dp2acc.mixed.low r26.w, r14.z, r5.y, r26.w
478[668b8071_0071603a] dp2acc.mixed.low r28.y, r14.z, r5.w, r28.y
479[668c802f_002f6030] dp2acc.mixed.low r11.w, r12.x, r6.y, r11.w
480[668b0035_00356031] dp2acc.mixed.low r13.y, r12.y, r5.z, r13.y
481[66898065_0065603a] dp2acc.mixed.low r25.y, r14.z, r4.w, r25.y
482[668c8039_0039603a] dp2acc.mixed.low r14.y, r14.z, r6.y, r14.y
483[668a8015_406b603a] dp2acc.mixed.high r5.y, r14.z, r5.y, r26.w
484[668b8017_4071603a] dp2acc.mixed.high r5.w, r14.z, r5.w, r28.y
485[668c8030_402f6030] dp2acc.mixed.high r12.x, r12.x, r6.y, r11.w
486[668b0035_40356031] dp2acc.mixed.high r13.y, r12.y, r5.z, r13.y
487[66898013_4065603a] dp2acc.mixed.high r4.w, r14.z, r4.w, r25.y
488[668c803a_4039603a] dp2acc.mixed.high r14.z, r14.z, r6.y, r14.y
489[668b0015_0015603b] dp2acc.mixed.low r5.y, r14.w, r5.z, r5.y
490[668c0017_0017603b] dp2acc.mixed.low r5.w, r14.w, r6.x, r5.w
491[668d0030_00306031] dp2acc.mixed.low r12.x, r12.y, r6.z, r12.x
492[66a28035_00356032] dp2acc.mixed.low r13.y, r12.z, r17.y, r13.y
493[668a0013_0013603b] dp2acc.mixed.low r4.w, r14.w, r5.x, r4.w
494[668d003a_003a603b] dp2acc.mixed.low r14.z, r14.w, r6.z, r14.z
495[668b0016_4015603b] dp2acc.mixed.high r5.z, r14.w, r5.z, r5.y
496[668c0018_4017603b] dp2acc.mixed.high r6.x, r14.w, r6.x, r5.w
497[668d0031_40306031] dp2acc.mixed.high r12.y, r12.y, r6.z, r12.x
498[66a28035_40356032] dp2acc.mixed.high r13.y, r12.z, r17.y, r13.y
499[668a0014_4013603b] dp2acc.mixed.high r5.x, r14.w, r5.x, r4.w
500[668d003b_403a603b] dp2acc.mixed.high r14.w, r14.w, r6.z, r14.z
501[66a28016_0016603c] dp2acc.mixed.low r5.z, r15.x, r17.y, r5.z
502[66a58018_0018603c] dp2acc.mixed.low r6.x, r15.x, r18.w, r6.x
503[66a98031_00316032] dp2acc.mixed.low r12.y, r12.z, r20.w, r12.y
504[669f8014_0014603c] dp2acc.mixed.low r5.x, r15.x, r15.w, r5.x
505[66a9803b_003b603c] dp2acc.mixed.low r14.w, r15.x, r20.w, r14.w
506[66a28045_4016603c] dp2acc.mixed.high r17.y, r15.x, r17.y, r5.z
507[66a5804b_4018603c] dp2acc.mixed.high r18.w, r15.x, r18.w, r6.x
508[66a98032_40316032] dp2acc.mixed.high r12.z, r12.z, r20.w, r12.y
509[669f803f_4014603c] dp2acc.mixed.high r15.w, r15.x, r15.w, r5.x
510[66a9803c_403b603c] dp2acc.mixed.high r15.x, r15.x, r20.w, r14.w
511[76b30036_00366041] (sy)dp2acc.mixed.low r13.z, r16.y, r25.z, r13.z
512[66b90034_00346041] dp2acc.mixed.low r13.x, r16.y, r28.z, r13.x
513[200cc001_00000042] mov.u32u32 r0.y, r16.z
514[66b60035_00356041] dp2acc.mixed.low r13.y, r16.y, r27.x, r13.y
515[66b30036_40366041] dp2acc.mixed.high r13.z, r16.y, r25.z, r13.z
516[66b90034_40346041] dp2acc.mixed.high r13.x, r16.y, r28.z, r13.x
517[66b60045_00456047] dp2acc.mixed.low r17.y, r17.w, r27.x, r17.y
518[66b60035_40356041] dp2acc.mixed.high r13.y, r16.y, r27.x, r13.y
519[668d8036_00366042] dp2acc.mixed.low r13.z, r16.z, r6.w, r13.z
520[66900034_00346001] dp2acc.mixed.low r13.x, r0.y, r8.x, r13.x
521[200cc001_00000042] mov.u32u32 r0.y, r16.z
522[66b9004b_004b6047] dp2acc.mixed.low r18.w, r17.w, r28.z, r18.w
523[668d8036_40366042] dp2acc.mixed.high r13.z, r16.z, r6.w, r13.z
524[66bc0032_00326041] dp2acc.mixed.low r12.z, r16.y, r30.x, r12.z
525[66900034_40346001] dp2acc.mixed.high r13.x, r0.y, r8.x, r13.x
526[200cc001_00000044] mov.u32u32 r0.y, r17.x
527[668e0036_00366043] dp2acc.mixed.low r13.z, r16.w, r7.x, r13.z
528[66b3003f_003f6047] dp2acc.mixed.low r15.w, r17.w, r25.z, r15.w
529[66908034_00346043] dp2acc.mixed.low r13.x, r16.w, r8.y, r13.x
530[66bc003c_003c6047] dp2acc.mixed.low r15.x, r17.w, r30.x, r15.x
531[668e0036_40366043] dp2acc.mixed.high r13.z, r16.w, r7.x, r13.z
532[668e8035_00356042] dp2acc.mixed.low r13.y, r16.z, r7.y, r13.y
533[66908034_40346043] dp2acc.mixed.high r13.x, r16.w, r8.y, r13.x
534[200cc002_00000043] mov.u32u32 r0.z, r16.w
535[66a00036_00366001] dp2acc.mixed.low r13.z, r0.y, r16.x, r13.z
536[200cc001_00000044] mov.u32u32 r0.y, r17.x
537[66b6006c_40456047] dp2acc.mixed.high r27.x, r17.w, r27.x, r17.y
538[66b90072_404b6047] dp2acc.mixed.high r28.z, r17.w, r28.z, r18.w
539[66bc0041_40326041] dp2acc.mixed.high r16.y, r16.y, r30.x, r12.z
540[66a60034_00346001] dp2acc.mixed.low r13.x, r0.y, r19.x, r13.x
541[200cc001_00000044] mov.u32u32 r0.y, r17.x
542[66b30066_403f6047] dp2acc.mixed.high r25.z, r17.w, r25.z, r15.w
543[668e8035_40356042] dp2acc.mixed.high r13.y, r16.z, r7.y, r13.y
544[66bc0047_403c6047] dp2acc.mixed.high r17.w, r17.w, r30.x, r15.x
545[66a00036_40366001] dp2acc.mixed.high r13.z, r0.y, r16.x, r13.z
546[200cc001_00000044] mov.u32u32 r0.y, r17.x
547[668e806c_006c6048] dp2acc.mixed.low r27.x, r18.x, r7.y, r27.x
548[66910041_00416042] dp2acc.mixed.low r16.y, r16.z, r8.z, r16.y
549[668d8066_00666048] dp2acc.mixed.low r25.z, r18.x, r6.w, r25.z
550[66a60034_40346001] dp2acc.mixed.high r13.x, r0.y, r19.x, r13.x
551[200cc001_00000048] mov.u32u32 r0.y, r18.x
552[668f8035_00356002] dp2acc.mixed.low r13.y, r0.z, r7.w, r13.y
553[66910047_00476048] dp2acc.mixed.low r17.w, r18.x, r8.z, r17.w
554[200cc002_00000043] mov.u32u32 r0.z, r16.w
555[66900072_00726001] dp2acc.mixed.low r28.z, r0.y, r8.x, r28.z
556[200cc001_00000048] mov.u32u32 r0.y, r18.x
557[668e801d_406c6048] dp2acc.mixed.high r7.y, r18.x, r7.y, r27.x
558[66910042_40416042] dp2acc.mixed.high r16.z, r16.z, r8.z, r16.y
559[668d801b_40666048] dp2acc.mixed.high r6.w, r18.x, r6.w, r25.z
560[668f8035_40356002] dp2acc.mixed.high r13.y, r0.z, r7.w, r13.y
561[66900020_40726001] dp2acc.mixed.high r8.x, r0.y, r8.x, r28.z
562[66910048_40476048] dp2acc.mixed.high r18.x, r18.x, r8.z, r17.w
563[200cc002_00000049] mov.u32u32 r0.z, r18.y
564[66918042_00426043] dp2acc.mixed.low r16.z, r16.w, r8.w, r16.z
565[668e001b_001b6049] dp2acc.mixed.low r6.w, r18.y, r7.x, r6.w
566[66908020_00206049] dp2acc.mixed.low r8.x, r18.y, r8.y, r8.x
567[66918048_00486049] dp2acc.mixed.low r18.x, r18.y, r8.w, r18.x
568[668f801d_001d6002] dp2acc.mixed.low r7.y, r0.z, r7.w, r7.y
569[200cc002_00000049] mov.u32u32 r0.z, r18.y
570[200cc001_0000004a] mov.u32u32 r0.y, r18.z
571[66918043_40426043] dp2acc.mixed.high r16.w, r16.w, r8.w, r16.z
572[668e001c_401b6049] dp2acc.mixed.high r7.x, r18.y, r7.x, r6.w
573[66908021_40206049] dp2acc.mixed.high r8.y, r18.y, r8.y, r8.x
574[668f801f_401d6002] dp2acc.mixed.high r7.w, r0.z, r7.w, r7.y
575[66918049_40486049] dp2acc.mixed.high r18.y, r18.y, r8.w, r18.x
576[66a30035_00356044] dp2acc.mixed.low r13.y, r17.x, r17.z, r13.y
577[66aa0043_00436044] dp2acc.mixed.low r16.w, r17.x, r21.x, r16.w
578[66a0001c_001c6001] dp2acc.mixed.low r7.x, r0.y, r16.x, r7.x
579[66a60021_0021604a] dp2acc.mixed.low r8.y, r18.z, r19.x, r8.y
580[66a3001f_001f604a] dp2acc.mixed.low r7.w, r18.z, r17.z, r7.w
581[66aa0049_0049604a] dp2acc.mixed.low r18.y, r18.z, r21.x, r18.y
582[200cc001_0000004a] mov.u32u32 r0.y, r18.z
583[66a30035_40356044] dp2acc.mixed.high r13.y, r17.x, r17.z, r13.y
584[66aa0033_40436044] dp2acc.mixed.high r12.w, r17.x, r21.x, r16.w
585[66a60030_4021604a] dp2acc.mixed.high r12.x, r18.z, r19.x, r8.y
586[66a30031_401f604a] dp2acc.mixed.high r12.y, r18.z, r17.z, r7.w
587[66aa002f_4049604a] dp2acc.mixed.high r11.w, r18.z, r21.x, r18.y
588[66a00032_401c6001] dp2acc.mixed.high r12.z, r0.y, r16.x, r7.x
589[00a00000_00000002] br p0.y, #l591
590[01000000_fffffe6d] jump #l187
591[421000c8_200100c8] l591:
591[421000c8_200100c8] add.u r50.x, r50.x, 1
592[42500036_00c90036] sub.u r13.z, r13.z, r50.y
593[42500035_00c90035] sub.u r13.y, r13.y, r50.y
594[42500034_00c90034] sub.u r13.x, r13.x, r50.y
595[42500033_00c90033] sub.u r12.w, r12.w, r50.y
596[42500032_00c20032] sub.u r12.z, r12.z, r48.z
597[42500031_00c20031] sub.u r12.y, r12.y, r48.z
598[42500030_00c20030] sub.u r12.x, r12.x, r48.z
599[4250002f_00c2002f] sub.u r11.w, r11.w, r48.z
600[40700b4b_001e002b] (rpt3)mul.f r18.w, (r)r10.w, r7.z
601[20144036_00000036] cov.s32f32 r13.z, r13.z
602[20144035_00000035] cov.s32f32 r13.y, r13.y
603[20144034_00000034] cov.s32f32 r13.x, r13.x
604[20144033_00000033] cov.s32f32 r12.w, r12.w
605[20144032_00000032] cov.s32f32 r12.z, r12.z
606[20144031_00000031] cov.s32f32 r12.y, r12.y
607[20144030_00000030] cov.s32f32 r12.x, r12.x
608[2014402f_0000002f] cov.s32f32 r11.w, r11.w
609[40700b2b_002a002b] (rpt3)mul.f r10.w, (r)r10.w, r10.z
610[63a5800c_000c0036] mad.f32 r3.x, r13.z, r18.w, r3.x
611[63a6000a_000a0035] mad.f32 r2.z, r13.y, r19.x, r2.z
612[63a68008_00080034] mad.f32 r2.x, r13.x, r19.y, r2.x
613[63a70006_00060033] mad.f32 r1.z, r12.w, r19.z, r1.z
614[6395800b_000b0032] mad.f32 r2.w, r12.z, r10.w, r2.w
615[63960009_00090031] mad.f32 r2.y, r12.y, r11.x, r2.y
616[63968007_00070030] mad.f32 r1.w, r12.x, r11.y, r1.w
617[63970005_0005002f] mad.f32 r1.y, r11.w, r11.z, r1.y
618[01000000_fffffdb4] jump #l30
619[429808f8_10080004] l619:
619[429808f8_10080004] (nop3) cmps.u.lt p0.x, r1.x, c2.x
620[00000200_00000000] (rpt2)nop
621[06820000_00000000] predt
622[46f000d7_2010100a] shr.b r53.w, c2.z, 16
623[465000d8_100a00c1] mull.u r54.x, r48.y, c2.z
624[46f000d9_201000c1] shr.b r54.y, r48.y, 16
625[465000d7_00d700c1] mull.u r53.w, r48.y, r53.w
626[465000d9_00d9100a] mull.u r54.y, c2.z, r54.y
627[46d000d7_201000d7] shl.b r53.w, r53.w, 16
628[46d000d9_201000d9] shl.b r54.y, r54.y, 16
629[421000d7_00d800d7] add.u r53.w, r53.w, r54.x
630[421000d9_00d700d9] add.u r54.y, r54.y, r53.w
631[46d0004f_20020000] shl.b r19.w, r0.x, 2
632[202cc050_00000004] mov.u32u32 r20.x, c1.x
633[202cc051_00000005] mov.u32u32 r20.y, c1.y
634[00000000_00000000] nop
635[4218184f_004f00d9] (ss)(nop3) add.u r19.w, r54.y, r19.w
636[00000200_00000000] (rpt2)nop
637[c0d6a14f_01800018] stg.a.u32 g[r20.x+(r19.w<<2)], r3.x, 1
638[07820000_00000000] prede
639[00000600_00000000] (rpt6)nop
640[42100052_20010004] add.u r20.z, r1.x, 1
641[42100053_20020004] add.u r20.w, r1.x, 2
642[42100854_20030004] (nop1) add.u r21.x, r1.x, 3
643[429040aa_10080052] cmps.u.lt hr42.z, r20.z, c2.x
644[429000f8_10080052] cmps.u.lt p0.x, r20.z, c2.x
645[429049ab_10080053] (rpt1)cmps.u.lt hr42.w, (r)r20.w, c2.x
646[00000300_00000000] (rpt3)nop
647[06820000_00000000] predt
648[46f000da_2010100a] shr.b r54.z, c2.z, 16
649[465000db_100a00c1] mull.u r54.w, r48.y, c2.z
650[46f000dc_201000c1] shr.b r55.x, r48.y, 16
651[465000da_00da00c1] mull.u r54.z, r48.y, r54.z
652[465000dc_00dc100a] mull.u r55.x, c2.z, r55.x
653[46d000da_201000da] shl.b r54.z, r54.z, 16
654[46d000dc_201000dc] shl.b r55.x, r55.x, 16
655[421000da_00db00da] add.u r54.z, r54.z, r54.w
656[421000dc_00da00dc] add.u r55.x, r55.x, r54.z
657[421000dc_200100dc] add.u r55.x, r55.x, 1
658[46d00057_20020000] shl.b r21.w, r0.x, 2
659[202cc058_00000004] mov.u32u32 r22.x, c1.x
660[202cc059_00000005] mov.u32u32 r22.y, c1.y
661[00000000_00000000] nop
662[42181857_005700dc] (ss)(nop3) add.u r21.w, r55.x, r21.w
663[00000200_00000000] (rpt2)nop
664[c0d6b157_01800014] stg.a.u32 g[r22.x+(r21.w<<2)], r2.z, 1
665[07820000_00000000] prede
666[00000600_00000000] (rpt6)nop
667[429808f8_10080053] (nop3) cmps.u.lt p0.x, r20.w, c2.x
668[00000200_00000000] (rpt2)nop
669[06820000_00000000] predt
670[46f000dd_2010100a] shr.b r55.y, c2.z, 16
671[465000de_100a00c1] mull.u r55.z, r48.y, c2.z
672[46f000df_201000c1] shr.b r55.w, r48.y, 16
673[465000dd_00dd00c1] mull.u r55.y, r48.y, r55.y
674[465000df_00df100a] mull.u r55.w, c2.z, r55.w
675[46d000dd_201000dd] shl.b r55.y, r55.y, 16
676[46d000df_201000df] shl.b r55.w, r55.w, 16
677[421000dd_00de00dd] add.u r55.y, r55.y, r55.z
678[421000df_00dd00df] add.u r55.w, r55.w, r55.y
679[421000df_200200df] add.u r55.w, r55.w, 2
680[46d0005a_20020000] shl.b r22.z, r0.x, 2
681[202cc05b_00000004] mov.u32u32 r22.w, c1.x
682[202cc05c_00000005] mov.u32u32 r23.x, c1.y
683[00000000_00000000] nop
684[4218185a_005a00df] (ss)(nop3) add.u r22.z, r55.w, r22.z
685[00000200_00000000] (rpt2)nop
686[c0d6b75a_01800010] stg.a.u32 g[r22.w+(r22.z<<2)], r2.x, 1
687[07820000_00000000] prede
688[00000600_00000000] (rpt6)nop
689[429808f8_10080054] (nop3) cmps.u.lt p0.x, r21.x, c2.x
690[00000200_00000000] (rpt2)nop
691[06820000_00000000] predt
692[46f000c0_2010100a] shr.b r48.x, c2.z, 16
693[465000c2_100a00c1] mull.u r48.z, r48.y, c2.z
694[465000c0_00c000c1] mull.u r48.x, r48.y, r48.x
695[46d000c0_201000c0] shl.b r48.x, r48.x, 16
696[46f000c1_201000c1] shr.b r48.y, r48.y, 16
697[421000c0_00c200c0] add.u r48.x, r48.x, r48.z
698[465000c1_00c1100a] mull.u r48.y, c2.z, r48.y
699[46d000c1_201000c1] shl.b r48.y, r48.y, 16
700[421000c1_00c000c1] add.u r48.y, r48.y, r48.x
701[421000c1_200300c1] add.u r48.y, r48.y, 3
702[46d0005d_20020000] shl.b r23.y, r0.x, 2
703[202cc05e_00000004] mov.u32u32 r23.z, c1.x
704[202cc05f_00000005] mov.u32u32 r23.w, c1.y
705[00000000_00000000] nop
706[4218185d_005d00c1] (ss)(nop3) add.u r23.y, r48.y, r23.y
707[00000200_00000000] (rpt2)nop
708[c0d6bd5d_0180000c] stg.a.u32 g[r23.z+(r23.y<<2)], r1.z, 1
709[07820000_00000000] prede
710[00000600_00000000] (rpt6)nop
711[429040c6_100900c6] cmps.u.lt hr49.z, r49.z, c2.y
712[429000fa_10080004] cmps.u.lt p0.z, r1.x, c2.x
713[42ad18f9_200000c6] (ss)(nop3) cmps.s.ne p0.y, hr49.z, h(0)
714[00000200_00000000] (rpt2)nop
715[00b0a020_00000011] brao !p0.y, !p0.z, #l732
716[46f000c4_2010100a] shr.b r49.x, c2.z, 16
717[465000c5_100a00c6] mull.u r49.y, r49.z, c2.z
718[46f000c7_201000c6] shr.b r49.w, r49.z, 16
719[465000c4_00c400c6] mull.u r49.x, r49.z, r49.x
720[465000c7_00c7100a] mull.u r49.w, c2.z, r49.w
721[46d000c4_201000c4] shl.b r49.x, r49.x, 16
722[46d000c7_201000c7] shl.b r49.w, r49.w, 16
723[421000c4_00c500c4] add.u r49.x, r49.x, r49.y
724[421000c7_00c400c7] add.u r49.w, r49.w, r49.x
725[46d00060_20020000] shl.b r24.x, r0.x, 2
726[202cc061_00000004] mov.u32u32 r24.y, c1.x
727[202cc062_00000005] mov.u32u32 r24.z, c1.y
728[00000000_00000000] nop
729[42181860_006000c7] (ss)(nop3) add.u r24.x, r49.w, r24.x
730[00000200_00000000] (rpt2)nop
731[c0d6c360_01800016] stg.a.u32 g[r24.y+(r24.x<<2)], r2.w, 1
732[4b8808f8_00aa00c6] l732:
732[4b8808f8_00aa00c6] (jp)(nop3) and.b p0.x, hr49.z, hr42.z
733[00000200_00000000] (rpt2)nop
734[06820000_00000000] predt
735[46f000c8_2010100a] shr.b r50.x, c2.z, 16
736[465000c9_100a00c6] mull.u r50.y, r49.z, c2.z
737[46f000ca_201000c6] shr.b r50.z, r49.z, 16
738[465000c8_00c800c6] mull.u r50.x, r49.z, r50.x
739[465000ca_00ca100a] mull.u r50.z, c2.z, r50.z
740[46d000c8_201000c8] shl.b r50.x, r50.x, 16
741[46d000ca_201000ca] shl.b r50.z, r50.z, 16
742[421000c8_00c900c8] add.u r50.x, r50.x, r50.y
743[421000ca_00c800ca] add.u r50.z, r50.z, r50.x
744[421000ca_200100ca] add.u r50.z, r50.z, 1
745[46d00063_20020000] shl.b r24.w, r0.x, 2
746[202cc064_00000004] mov.u32u32 r25.x, c1.x
747[202cc065_00000005] mov.u32u32 r25.y, c1.y
748[00000000_00000000] nop
749[42181863_006300ca] (ss)(nop3) add.u r24.w, r50.z, r24.w
750[00000200_00000000] (rpt2)nop
751[c0d6c963_01800012] stg.a.u32 g[r25.x+(r24.w<<2)], r2.y, 1
752[07820000_00000000] prede
753[00000600_00000000] (rpt6)nop
754[438808f8_00ab00c6] (nop3) and.b p0.x, hr49.z, hr42.w
755[00000200_00000000] (rpt2)nop
756[06820000_00000000] predt
757[46f000cb_2010100a] shr.b r50.w, c2.z, 16
758[465000cc_100a00c6] mull.u r51.x, r49.z, c2.z
759[46f000cd_201000c6] shr.b r51.y, r49.z, 16
760[465000cb_00cb00c6] mull.u r50.w, r49.z, r50.w
761[465000cd_00cd100a] mull.u r51.y, c2.z, r51.y
762[46d000cb_201000cb] shl.b r50.w, r50.w, 16
763[46d000cd_201000cd] shl.b r51.y, r51.y, 16
764[421000cb_00cc00cb] add.u r50.w, r50.w, r51.x
765[421000cd_00cb00cd] add.u r51.y, r51.y, r50.w
766[421000cd_200200cd] add.u r51.y, r51.y, 2
767[46d00066_20020000] shl.b r25.z, r0.x, 2
768[202cc067_00000004] mov.u32u32 r25.w, c1.x
769[202cc068_00000005] mov.u32u32 r26.x, c1.y
770[00000000_00000000] nop
771[42181866_006600cd] (ss)(nop3) add.u r25.z, r51.y, r25.z
772[00000200_00000000] (rpt2)nop
773[c0d6cf66_0180000e] stg.a.u32 g[r25.w+(r25.z<<2)], r1.w, 1
774[07820000_00000000] prede
775[00000600_00000000] (rpt6)nop
776[438808f8_00ac00c6] (nop3) and.b p0.x, hr49.z, hr43.x
777[00000200_00000000] (rpt2)nop
778[06820000_00000000] predt
779[46f000ce_2010100a] shr.b r51.z, c2.z, 16
780[465000cf_100a00c6] mull.u r51.w, r49.z, c2.z
781[465000ce_00ce00c6] mull.u r51.z, r49.z, r51.z
782[46d000ce_201000ce] shl.b r51.z, r51.z, 16
783[46f000c6_201000c6] shr.b r49.z, r49.z, 16
784[421000ce_00cf00ce] add.u r51.z, r51.z, r51.w
785[465000c6_00c6100a] mull.u r49.z, c2.z, r49.z
786[46d000c6_201000c6] shl.b r49.z, r49.z, 16
787[421000c6_00ce00c6] add.u r49.z, r49.z, r51.z
788[421000c6_200300c6] add.u r49.z, r49.z, 3
789[46d00000_20020000] shl.b r0.x, r0.x, 2
790[202cc069_00000004] mov.u32u32 r26.y, c1.x
791[202cc06a_00000005] mov.u32u32 r26.z, c1.y
792[00000000_00000000] nop
793[42181800_000000c6] (ss)(nop3) add.u r0.x, r49.z, r0.x
794[00000200_00000000] (rpt2)nop
795[c0d6d300_0180000a] stg.a.u32 g[r26.y+(r0.x<<2)], r1.y, 1
796[07820000_00000000] prede
797[08000600_00000000] l797:
797[08000600_00000000] (jp)(rpt6)nop
798[03000000_00000000] end
799[00000000_00000000] nop
800[00000000_00000000] nop
801[00000000_00000000] nop
802[00000000_00000000] nop
803[00000000_00000000] nop
804[00000000_00000000] nop
805[00000000_00000000] nop
806[00000000_00000000] nop
807[00000000_00000000] nop
808[00000000_00000000] nop
809[00000000_00000000] nop
810[00000000_00000000] nop
811[00000000_00000000] nop
812[00000000_00000000] nop
813[00000000_00000000] nop
814[00000000_00000000] nop
815[00000000_00000000] nop
