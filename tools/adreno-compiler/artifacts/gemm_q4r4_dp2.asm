  0[03820000_00000008] shps #l8
  1[02820000_00000007] getone #l8
  2[421000c3_27ff100d] add.u r48.w, c3.y, -1
  3[46f000c4_2002100b] shr.b r49.x, c2.w, 2
  4[00001000_00000000] (ss)nop
  5[c7060010_01800186] stc.u32 c[16], r48.w, 1
  6[c7060011_01800188] stc.u32 c[17], r49.x, 1
  7[14021000_00000000] (sy)(ss)shpe
  8[4ed000c0_200600c0] l8:
  8[4ed000c0_200600c0] (jp)shl.b r48.x, r48.x, 6
  9[46d000c1_200100c1] shl.b r48.y, r48.y, 1
 10[429340ca_100d00c1] cmps.u.ge hr50.z, r48.y, c3.y
 11[20244003_0000000a] mov.f32f32 r0.w, c2.z
 12[204cc004_00000000] mov.u32u32 r1.x, 0
 13[42101000_000000c0] (ss)add.u r0.x, r48.x, r0.x
 14[42ad00fa_200000ca] (nop2) cmps.s.ne p0.z, hr50.z, h(0)
 15[46d80805_20020000] (nop3) shl.b r1.y, r0.x, 2
 16[429b08f9_100c0005] (nop3) cmps.u.ge p0.y, r1.y, c3.x
 17[00000200_00000000] (rpt2)nop
 18[00c04020_000001d9] brao p0.z, p0.y, #l491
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
 31[429340d2_100a00c8] l31:
 31[429340d2_100a00c8] cmps.u.ge hr52.z, r50.x, c2.z
 32[42ad18f9_200000d2] (ss)(nop3) cmps.s.ne p0.y, hr52.z, h(0)
 33[00000200_00000000] (rpt2)nop
 34[00a00000_00000117] br p0.y, #l313
 35[46f000ca_2010100a] shr.b r50.z, c2.z, 16
 36[465000cb_100a00c1] mull.u r50.w, r48.y, c2.z
 37[46f000cc_201000c1] shr.b r51.x, r48.y, 16
 38[465000ca_00ca00c1] mull.u r50.z, r48.y, r50.z
 39[465000cc_00cc100a] mull.u r51.x, c2.z, r51.x
 40[46d000ca_201000ca] shl.b r50.z, r50.z, 16
 41[46d000cc_201000cc] shl.b r51.x, r51.x, 16
 42[421000ca_00cb00ca] add.u r50.z, r50.z, r50.w
 43[421000cc_00ca00cc] add.u r51.x, r51.x, r50.z
 44[421000cc_00c800cc] add.u r51.x, r51.x, r50.x
 45[46f000cd_2010100a] shr.b r51.y, c2.z, 16
 46[465000ce_100a00c7] mull.u r51.z, r49.w, c2.z
 47[46f000cf_201000c7] shr.b r51.w, r49.w, 16
 48[465000cd_00cd00c7] mull.u r51.y, r49.w, r51.y
 49[465000cf_00cf100a] mull.u r51.w, c2.z, r51.w
 50[46d000cd_201000cd] shl.b r51.y, r51.y, 16
 51[46d000cf_201000cf] shl.b r51.w, r51.w, 16
 52[421000cd_00ce00cd] add.u r51.y, r51.y, r51.z
 53[421000cf_00cd00cf] add.u r51.w, r51.w, r51.y
 54[421000cf_00c800cf] add.u r51.w, r51.w, r50.x
 55[46d000d0_200300cf] shl.b r52.x, r51.w, 3
 56[4650000e_100a0000] mull.u r3.z, r0.x, c2.z
 57[202cc00f_00000006] mov.u32u32 r3.w, c1.z
 58[6181800e_000e0000] madsh.m16 r3.z, r0.x, r0.w, r3.z
 59[202cc010_00000007] mov.u32u32 r4.x, c1.w
 60[6180000e_000e100a] madsh.m16 r3.z, c2.z, r0.x, r3.z
 61[202cc011_00000004] mov.u32u32 r4.y, c1.x
 62[200cd01c_000000cc] (ss)mov.u32u32 r7.x, r51.x
 63[46d000cc_200300cc] shl.b r51.x, r51.x, 3
 64[202cc012_00000005] mov.u32u32 r4.z, c1.y
 65[4210000e_00c8000e] add.u r3.z, r3.z, r50.x
 66[421000c8_200100c8] add.u r50.x, r50.x, 1
 67[202cc013_00000000] mov.u32u32 r4.w, c0.x
 68[202cc014_00000001] mov.u32u32 r5.x, c0.y
 69[202cc015_00000002] mov.u32u32 r5.y, c0.z
 70[202cc016_00000003] mov.u32u32 r5.z, c0.w
 71[c006001d_04c3f039] ldg.a.u32 r7.y, g[r3.w+(r7.x<<5)], 4
 72[200cc022_000000cf] mov.u32u32 r8.z, r51.w
 73[42100023_200400d0] add.u r8.w, r52.x, 4
 74[42101021_200400cc] (ss)add.u r8.y, r51.x, 4
 75[46d00017_2004000e] shl.b r5.w, r3.z, 4
 76[204cc018_0f0f0f0f] mov.u32u32 r6.x, 0xf0f0f0f
 77[00000100_00000000] (rpt1)nop
 78[42100019_20040017] add.u r6.y, r5.w, 4
 79[4210001a_20080017] add.u r6.z, r5.w, 8
 80[c0060024_04c3c043] ldg.a.u32 r9.x, g[r3.w+(r8.y<<2)], 4
 81[c0060028_02c45039] ldg.a.u32 r10.x, g[r4.y+(r7.x<<3)], 2
 82[c006002a_04c3f045] ldg.a.u32 r10.z, g[r3.w+(r8.z<<5)], 4
 83[c006002e_04c3c047] ldg.a.u32 r11.z, g[r3.w+(r8.w<<2)], 4
 84[c0060032_02c45045] ldg.a.u32 r12.z, g[r4.y+(r8.z<<3)], 2
 85[c0060034_04c4e01d] ldg.a.u32 r13.x, g[r4.w+(r3.z<<4)], 4
 86[4210001b_200c0017] add.u r6.w, r5.w, 12
 87[c0060038_04c5402f] ldg.a.u32 r14.x, g[r5.y+(r5.w<<2)], 4
 88[5390003c_10200038] (sy)and.b r15.x, r14.x, c8.x
 89[200cc0d1_00000029] mov.u32u32 r52.y, r10.y
 90[200cc0d2_00000033] mov.u32u32 r52.z, r12.w
 91[4390003d_10200039] and.b r15.y, r14.y, c8.x
 92[669e0001_0004601d] dp2acc.mixed.low r0.y, r7.y, r15.x, r1.x
 93[4390093e_1020003a] (rpt1)and.b r15.z, (r)r14.z, c8.x
 94[641c0438_00183004] shrm r14.x, 4, r14.x, r6.x
 95[669e0001_4001601d] dp2acc.mixed.high r0.y, r7.y, r15.x, r0.y
 96[46d010d1_200300d1] (ss)shl.b r52.y, r52.y, 3
 97[46d000d2_200300d2] shl.b r52.z, r52.z, 3
 98[200cc002_00000025] mov.u32u32 r0.z, r9.y
 99[641c8539_0018b004] (rpt1)shrm r14.y, 4, (r)r14.y, r6.x
100[669e8001_0001601e] dp2acc.mixed.low r0.y, r7.z, r15.y, r0.y
101[641d843b_00183004] shrm r14.w, 4, r14.w, r6.x
102[4070000e_00280034] mul.f r3.z, r13.x, r10.x
103[40700034_00320034] mul.f r13.x, r13.x, r12.z
104[669e8001_4001601e] dp2acc.mixed.high r0.y, r7.z, r15.y, r0.y
105[4070000f_00280035] mul.f r3.w, r13.y, r10.x
106[40700035_00320035] mul.f r13.y, r13.y, r12.z
107[40700010_00280036] mul.f r4.x, r13.z, r10.x
108[669f0001_0001601f] dp2acc.mixed.low r0.y, r7.w, r15.z, r0.y
109[40700011_00280037] mul.f r4.y, r13.w, r10.x
110[40700936_00320036] (rpt1)mul.f r13.z, (r)r13.z, r12.z
111[669f0801_4001e01f] (nop3) dp2acc.mixed.high r0.y, r7.w, r15.z, r0.y
112[669f8801_0001e020] (nop3) dp2acc.mixed.low r0.y, r8.x, r15.w, r0.y
113[669f8801_4001e020] (nop3) dp2acc.mixed.high r0.y, r8.x, r15.w, r0.y
114[669c0801_0001e024] (nop3) dp2acc.mixed.low r0.y, r9.x, r14.x, r0.y
115[669c0801_4001e024] (nop3) dp2acc.mixed.high r0.y, r9.x, r14.x, r0.y
116[669c8001_00016002] dp2acc.mixed.low r0.y, r0.z, r14.y, r0.y
117[200cc002_00000025] mov.u32u32 r0.z, r9.y
118[00000200_00000000] (rpt2)nop
119[669c8001_40016002] dp2acc.mixed.high r0.y, r0.z, r14.y, r0.y
120[200cc002_00000027] mov.u32u32 r0.z, r9.w
121[00000100_00000000] (rpt1)nop
122[669d0801_0001e026] (nop3) dp2acc.mixed.low r0.y, r9.z, r14.z, r0.y
123[669d0801_4001e026] (nop3) dp2acc.mixed.high r0.y, r9.z, r14.z, r0.y
124[669d8001_00016002] dp2acc.mixed.low r0.y, r0.z, r14.w, r0.y
125[200cc002_00000027] mov.u32u32 r0.z, r9.w
126[00000200_00000000] (rpt2)nop
127[669d8001_40016002] dp2acc.mixed.high r0.y, r0.z, r14.w, r0.y
128[200cc002_00000025] mov.u32u32 r0.z, r9.y
129[00000100_00000000] (rpt1)nop
130[42581801_00d10001] (ss)(nop3) sub.u r0.y, r0.y, r52.y
131[20144001_00000001] cov.s32f32 r0.y, r0.y
132[00000200_00000000] (rpt2)nop
133[6387000d_000d0001] mad.f32 r3.y, r0.y, r3.z, r3.y
134[200cc001_0000002a] mov.u32u32 r0.y, r10.z
135[00000200_00000000] (rpt2)nop
136[669e0012_00046001] dp2acc.mixed.low r4.z, r0.y, r15.x, r1.x
137[200cc001_0000002a] mov.u32u32 r0.y, r10.z
138[00000200_00000000] (rpt2)nop
139[669e083c_4012e001] (nop3) dp2acc.mixed.high r15.x, r0.y, r15.x, r4.z
140[669e883c_003ce02b] (nop3) dp2acc.mixed.low r15.x, r10.w, r15.y, r15.x
141[669e883d_403ce02b] (nop3) dp2acc.mixed.high r15.y, r10.w, r15.y, r15.x
142[669f083d_003de02c] (nop3) dp2acc.mixed.low r15.y, r11.x, r15.z, r15.y
143[669f083e_403de02c] (nop3) dp2acc.mixed.high r15.z, r11.x, r15.z, r15.y
144[669f883e_003ee02d] (nop3) dp2acc.mixed.low r15.z, r11.y, r15.w, r15.z
145[669f883f_403ee02d] (nop3) dp2acc.mixed.high r15.w, r11.y, r15.w, r15.z
146[669c083f_003fe02e] (nop3) dp2acc.mixed.low r15.w, r11.z, r14.x, r15.w
147[669c0838_403fe02e] (nop3) dp2acc.mixed.high r14.x, r11.z, r14.x, r15.w
148[669c8838_0038e02f] (nop3) dp2acc.mixed.low r14.x, r11.w, r14.y, r14.x
149[669c8839_4038e02f] (nop3) dp2acc.mixed.high r14.y, r11.w, r14.y, r14.x
150[669d0839_0039e030] (nop3) dp2acc.mixed.low r14.y, r12.x, r14.z, r14.y
151[669d083a_4039e030] (nop3) dp2acc.mixed.high r14.z, r12.x, r14.z, r14.y
152[669d883a_003ae031] (nop3) dp2acc.mixed.low r14.z, r12.y, r14.w, r14.z
153[669d883b_403ae031] (nop3) dp2acc.mixed.high r14.w, r12.y, r14.w, r14.z
154[4258083b_00d2003b] (nop3) sub.u r14.w, r14.w, r52.z
155[2014403b_0000003b] cov.s32f32 r14.w, r14.w
156[00000200_00000000] (rpt2)nop
157[639a000c_000c003b] mad.f32 r3.x, r14.w, r13.x, r3.x
158[c0060038_04c54033] ldg.a.u32 r14.x, g[r5.y+(r6.y<<2)], 4
159[53900b3c_10200038] (sy)(rpt3)and.b r15.x, (r)r14.x, c8.x
160[669e0001_0004601d] dp2acc.mixed.low r0.y, r7.y, r15.x, r1.x
161[641c0638_0018b004] (rpt2)shrm r14.x, 4, (r)r14.x, r6.x
162[669e0001_4001601d] dp2acc.mixed.high r0.y, r7.y, r15.x, r0.y
163[641d843b_0018b004] (nop2) shrm r14.w, 4, r14.w, r6.x
164[669e8801_0001e01e] (nop3) dp2acc.mixed.low r0.y, r7.z, r15.y, r0.y
165[669e8801_4001e01e] (nop3) dp2acc.mixed.high r0.y, r7.z, r15.y, r0.y
166[669f0801_0001e01f] (nop3) dp2acc.mixed.low r0.y, r7.w, r15.z, r0.y
167[669f0801_4001e01f] (nop3) dp2acc.mixed.high r0.y, r7.w, r15.z, r0.y
168[669f8801_0001e020] (nop3) dp2acc.mixed.low r0.y, r8.x, r15.w, r0.y
169[669f8801_4001e020] (nop3) dp2acc.mixed.high r0.y, r8.x, r15.w, r0.y
170[669c0801_0001e024] (nop3) dp2acc.mixed.low r0.y, r9.x, r14.x, r0.y
171[669c0801_4001e024] (nop3) dp2acc.mixed.high r0.y, r9.x, r14.x, r0.y
172[669c8001_00016002] dp2acc.mixed.low r0.y, r0.z, r14.y, r0.y
173[200cc002_00000025] mov.u32u32 r0.z, r9.y
174[00000200_00000000] (rpt2)nop
175[669c8001_40016002] dp2acc.mixed.high r0.y, r0.z, r14.y, r0.y
176[200cc002_00000027] mov.u32u32 r0.z, r9.w
177[00000100_00000000] (rpt1)nop
178[669d0801_0001e026] (nop3) dp2acc.mixed.low r0.y, r9.z, r14.z, r0.y
179[669d0801_4001e026] (nop3) dp2acc.mixed.high r0.y, r9.z, r14.z, r0.y
180[669d8001_00016002] dp2acc.mixed.low r0.y, r0.z, r14.w, r0.y
181[200cc002_00000027] mov.u32u32 r0.z, r9.w
182[00000200_00000000] (rpt2)nop
183[669d8801_4001e002] (nop3) dp2acc.mixed.high r0.y, r0.z, r14.w, r0.y
184[42580801_00d10001] (nop3) sub.u r0.y, r0.y, r52.y
185[20144001_00000001] cov.s32f32 r0.y, r0.y
186[00000200_00000000] (rpt2)nop
187[6387800b_000b0001] mad.f32 r2.w, r0.y, r3.w, r2.w
188[200cc001_0000002a] mov.u32u32 r0.y, r10.z
189[00000200_00000000] (rpt2)nop
190[669e0002_00046001] dp2acc.mixed.low r0.z, r0.y, r15.x, r1.x
191[200cc001_0000002a] mov.u32u32 r0.y, r10.z
192[00000200_00000000] (rpt2)nop
193[669e003c_40026001] dp2acc.mixed.high r15.x, r0.y, r15.x, r0.z
194[200cc001_00000024] mov.u32u32 r0.y, r9.x
195[200cc002_0000001d] mov.u32u32 r0.z, r7.y
196[00000000_00000000] nop
197[669e883c_003ce02b] (nop3) dp2acc.mixed.low r15.x, r10.w, r15.y, r15.x
198[669e883d_403ce02b] (nop3) dp2acc.mixed.high r15.y, r10.w, r15.y, r15.x
199[669f083d_003de02c] (nop3) dp2acc.mixed.low r15.y, r11.x, r15.z, r15.y
200[669f083e_403de02c] (nop3) dp2acc.mixed.high r15.z, r11.x, r15.z, r15.y
201[669f883e_003ee02d] (nop3) dp2acc.mixed.low r15.z, r11.y, r15.w, r15.z
202[669f883f_403ee02d] (nop3) dp2acc.mixed.high r15.w, r11.y, r15.w, r15.z
203[669c083f_003fe02e] (nop3) dp2acc.mixed.low r15.w, r11.z, r14.x, r15.w
204[669c0838_403fe02e] (nop3) dp2acc.mixed.high r14.x, r11.z, r14.x, r15.w
205[669c8838_0038e02f] (nop3) dp2acc.mixed.low r14.x, r11.w, r14.y, r14.x
206[669c8839_4038e02f] (nop3) dp2acc.mixed.high r14.y, r11.w, r14.y, r14.x
207[669d0839_0039e030] (nop3) dp2acc.mixed.low r14.y, r12.x, r14.z, r14.y
208[669d083a_4039e030] (nop3) dp2acc.mixed.high r14.z, r12.x, r14.z, r14.y
209[669d883a_003ae031] (nop3) dp2acc.mixed.low r14.z, r12.y, r14.w, r14.z
210[669d883b_403ae031] (nop3) dp2acc.mixed.high r14.w, r12.y, r14.w, r14.z
211[4258083b_00d2003b] (nop3) sub.u r14.w, r14.w, r52.z
212[2014403b_0000003b] cov.s32f32 r14.w, r14.w
213[00000200_00000000] (rpt2)nop
214[639a800a_000a003b] mad.f32 r2.z, r14.w, r13.y, r2.z
215[c0060032_04c54035] ldg.a.u32 r12.z, g[r5.y+(r6.z<<2)], 4
216[00001000_00000000] (ss)nop
217[c0060012_04c54037] ldg.a.u32 r4.z, g[r5.y+(r6.w<<2)], 4
218[53900b38_10200032] (sy)(rpt3)and.b r14.x, (r)r12.z, c8.x
219[669c003c_0004601d] dp2acc.mixed.low r15.x, r7.y, r14.x, r1.x
220[64190632_0018b004] (rpt2)shrm r12.z, 4, (r)r12.z, r6.x
221[669c003c_403c601d] dp2acc.mixed.high r15.x, r7.y, r14.x, r15.x
222[43900a19_10200012] (rpt2)and.b r6.y, (r)r4.z, c8.x
223[669c803c_003c601e] dp2acc.mixed.low r15.x, r7.z, r14.y, r15.x
224[668c8021_0004601d] dp2acc.mixed.low r8.y, r7.y, r6.y, r1.x
225[668c8022_0004602a] dp2acc.mixed.low r8.z, r10.z, r6.y, r1.x
226[4390001c_10200015] and.b r7.x, r5.y, c8.x
227[669c803c_403c601e] dp2acc.mixed.high r15.x, r7.z, r14.y, r15.x
228[668c801d_40216002] dp2acc.mixed.high r7.y, r0.z, r6.y, r8.y
229[64090512_0018b004] (rpt1)shrm r4.z, 4, (r)r4.z, r6.x
230[669d003c_003c601f] dp2acc.mixed.low r15.x, r7.w, r14.z, r15.x
231[668d001d_001d601e] dp2acc.mixed.low r7.y, r7.z, r6.z, r7.y
232[640a0414_00183004] shrm r5.x, 4, r5.x, r6.x
233[641a8435_00183004] shrm r13.y, 4, r13.y, r6.x
234[669d003c_403c601f] dp2acc.mixed.high r15.x, r7.w, r14.z, r15.x
235[668d001e_401d601e] dp2acc.mixed.high r7.z, r7.z, r6.z, r7.y
236[640a8c18_00183004] (nop1) shrm r6.x, 4, r5.y, r6.x
237[669d803c_003c6020] dp2acc.mixed.low r15.x, r8.x, r14.w, r15.x
238[668d801e_001ee01f] (nop2) dp2acc.mixed.low r7.z, r7.w, r6.w, r7.z
239[669d803c_403c6020] dp2acc.mixed.high r15.x, r8.x, r14.w, r15.x
240[668d801f_401ee01f] (nop2) dp2acc.mixed.high r7.w, r7.w, r6.w, r7.z
241[6699003c_003c6001] dp2acc.mixed.low r15.x, r0.y, r12.z, r15.x
242[200cc001_00000024] mov.u32u32 r0.y, r9.x
243[668e001f_001fe020] (nop2) dp2acc.mixed.low r7.w, r8.x, r7.x, r7.w
244[6699003c_403c6001] dp2acc.mixed.high r15.x, r0.y, r12.z, r15.x
245[200cc001_00000026] mov.u32u32 r0.y, r9.z
246[668e0820_401f6020] (nop1) dp2acc.mixed.high r8.x, r8.x, r7.x, r7.w
247[6699883c_003ce025] (nop3) dp2acc.mixed.low r15.x, r9.y, r12.w, r15.x
248[6699883c_403ce025] (nop3) dp2acc.mixed.high r15.x, r9.y, r12.w, r15.x
249[669a003c_003c6001] dp2acc.mixed.low r15.x, r0.y, r13.x, r15.x
250[200cc001_00000026] mov.u32u32 r0.y, r9.z
251[00000200_00000000] (rpt2)nop
252[669a003c_403c6001] dp2acc.mixed.high r15.x, r0.y, r13.x, r15.x
253[200cc001_0000002a] mov.u32u32 r0.y, r10.z
254[00000100_00000000] (rpt1)nop
255[669a803c_003c6027] dp2acc.mixed.low r15.x, r9.w, r13.y, r15.x
256[669c003d_00046001] dp2acc.mixed.low r15.y, r0.y, r14.x, r1.x
257[200cc001_00000024] mov.u32u32 r0.y, r9.x
258[00000000_00000000] nop
259[669a803c_403c6027] dp2acc.mixed.high r15.x, r9.w, r13.y, r15.x
260[669c0038_403d602a] dp2acc.mixed.high r14.x, r10.z, r14.x, r15.y
261[668c802a_4022602a] dp2acc.mixed.high r10.z, r10.z, r6.y, r8.z
262[66890020_00206001] dp2acc.mixed.low r8.x, r0.y, r4.z, r8.x
263[200cc001_00000024] mov.u32u32 r0.y, r9.x
264[669c8038_0038602b] dp2acc.mixed.low r14.x, r10.w, r14.y, r14.x
265[668d002a_002a602b] dp2acc.mixed.low r10.z, r10.w, r6.z, r10.z
266[4250003c_00d1003c] sub.u r15.x, r15.x, r52.y
267[66890024_40206001] dp2acc.mixed.high r9.x, r0.y, r4.z, r8.x
268[669c8039_4038602b] dp2acc.mixed.high r14.y, r10.w, r14.y, r14.x
269[668d002b_402a602b] dp2acc.mixed.high r10.w, r10.w, r6.z, r10.z
270[2014403c_0000003c] cov.s32f32 r15.x, r15.x
271[66898024_00246025] dp2acc.mixed.low r9.x, r9.y, r4.w, r9.x
272[669d0039_0039602c] dp2acc.mixed.low r14.y, r11.x, r14.z, r14.y
273[668d802b_002b602c] dp2acc.mixed.low r10.w, r11.x, r6.w, r10.w
274[63880009_0009003c] mad.f32 r2.y, r15.x, r4.x, r2.y
275[66898025_40246025] dp2acc.mixed.high r9.y, r9.y, r4.w, r9.x
276[669d003a_4039602c] dp2acc.mixed.high r14.z, r11.x, r14.z, r14.y
277[668d882c_402b602c] (nop1) dp2acc.mixed.high r11.x, r11.x, r6.w, r10.w
278[668a0025_00256026] dp2acc.mixed.low r9.y, r9.z, r5.x, r9.y
279[669d803a_003a602d] dp2acc.mixed.low r14.z, r11.y, r14.w, r14.z
280[668e082c_002c602d] (nop1) dp2acc.mixed.low r11.x, r11.y, r7.x, r11.x
281[668a0026_40256026] dp2acc.mixed.high r9.z, r9.z, r5.x, r9.y
282[669d803b_403a602d] dp2acc.mixed.high r14.w, r11.y, r14.w, r14.z
283[668e082d_402c602d] (nop1) dp2acc.mixed.high r11.y, r11.y, r7.x, r11.x
284[668c0026_00266027] dp2acc.mixed.low r9.z, r9.w, r6.x, r9.z
285[6699003b_003b602e] dp2acc.mixed.low r14.w, r11.z, r12.z, r14.w
286[6689082d_002d602e] (nop1) dp2acc.mixed.low r11.y, r11.z, r4.z, r11.y
287[668c0027_40266027] dp2acc.mixed.high r9.w, r9.w, r6.x, r9.z
288[66990032_403b602e] dp2acc.mixed.high r12.z, r11.z, r12.z, r14.w
289[6689082e_402d602e] (nop1) dp2acc.mixed.high r11.z, r11.z, r4.z, r11.y
290[42500027_00d10027] sub.u r9.w, r9.w, r52.y
291[66998032_0032602f] dp2acc.mixed.low r12.z, r11.w, r12.w, r12.z
292[6689882e_002e602f] (nop1) dp2acc.mixed.low r11.z, r11.w, r4.w, r11.z
293[20144027_00000027] cov.s32f32 r9.w, r9.w
294[66998033_4032602f] dp2acc.mixed.high r12.w, r11.w, r12.w, r12.z
295[6689882f_402e602f] (nop1) dp2acc.mixed.high r11.w, r11.w, r4.w, r11.z
296[63888007_00070027] mad.f32 r1.w, r9.w, r4.y, r1.w
297[669a0033_00336030] dp2acc.mixed.low r12.w, r12.x, r13.x, r12.w
298[668a002f_002fe030] (nop2) dp2acc.mixed.low r11.w, r12.x, r5.x, r11.w
299[669a0034_40336030] dp2acc.mixed.high r13.x, r12.x, r13.x, r12.w
300[668a0030_402fe030] (nop2) dp2acc.mixed.high r12.x, r12.x, r5.x, r11.w
301[669a8034_00346031] dp2acc.mixed.low r13.x, r12.y, r13.y, r13.x
302[668c0030_0030e031] (nop2) dp2acc.mixed.low r12.x, r12.y, r6.x, r12.x
303[669a8035_40346031] dp2acc.mixed.high r13.y, r12.y, r13.y, r13.x
304[668c0031_4030e031] (nop2) dp2acc.mixed.high r12.y, r12.y, r6.x, r12.x
305[42500035_00d20035] sub.u r13.y, r13.y, r52.z
306[42580031_00d20031] (nop2) sub.u r12.y, r12.y, r52.z
307[20144035_00000035] cov.s32f32 r13.y, r13.y
308[20144031_00000031] cov.s32f32 r12.y, r12.y
309[00000100_00000000] (rpt1)nop
310[639b0008_00080035] mad.f32 r2.x, r13.y, r13.z, r2.x
311[639b8006_00060031] mad.f32 r1.z, r12.y, r13.w, r1.z
312[01000000_fffffee7] jump #l31
313[429808f8_100c0005] l313:
313[429808f8_100c0005] (nop3) cmps.u.lt p0.x, r1.y, c3.x
314[00000200_00000000] (rpt2)nop
315[06820000_00000000] predt
316[46f000d3_2010100e] shr.b r52.w, c3.z, 16
317[465000d4_100e00c1] mull.u r53.x, r48.y, c3.z
318[46f000d5_201000c1] shr.b r53.y, r48.y, 16
319[465000d3_00d300c1] mull.u r52.w, r48.y, r52.w
320[465000d5_00d5100e] mull.u r53.y, c3.z, r53.y
321[46d000d3_201000d3] shl.b r52.w, r52.w, 16
322[46d000d5_201000d5] shl.b r53.y, r53.y, 16
323[421000d3_00d400d3] add.u r52.w, r52.w, r53.x
324[421000d5_00d300d5] add.u r53.y, r53.y, r52.w
325[46d00023_20020000] shl.b r8.w, r0.x, 2
326[202cc024_00000008] mov.u32u32 r9.x, c2.x
327[202cc025_00000009] mov.u32u32 r9.y, c2.y
328[00000000_00000000] nop
329[42181823_002300d5] (ss)(nop3) add.u r8.w, r53.y, r8.w
330[00000200_00000000] (rpt2)nop
331[c0d64923_0180001a] stg.a.u32 g[r9.x+(r8.w<<2)], r3.y, 1
332[07820000_00000000] prede
333[00000600_00000000] (rpt6)nop
334[42100026_20010005] add.u r9.z, r1.y, 1
335[42100027_20020005] add.u r9.w, r1.y, 2
336[42100828_20030005] (nop1) add.u r10.x, r1.y, 3
337[42904052_100c0026] cmps.u.lt hr20.z, r9.z, c3.x
338[429000f8_100c0026] cmps.u.lt p0.x, r9.z, c3.x
339[42904953_100c0027] (rpt1)cmps.u.lt hr20.w, (r)r9.w, c3.x
340[00000300_00000000] (rpt3)nop
341[06820000_00000000] predt
342[46f000d6_2010100e] shr.b r53.z, c3.z, 16
343[465000d7_100e00c1] mull.u r53.w, r48.y, c3.z
344[46f000d8_201000c1] shr.b r54.x, r48.y, 16
345[465000d6_00d600c1] mull.u r53.z, r48.y, r53.z
346[465000d8_00d8100e] mull.u r54.x, c3.z, r54.x
347[46d000d6_201000d6] shl.b r53.z, r53.z, 16
348[46d000d8_201000d8] shl.b r54.x, r54.x, 16
349[421000d6_00d700d6] add.u r53.z, r53.z, r53.w
350[421000d8_00d600d8] add.u r54.x, r54.x, r53.z
351[421000d8_200100d8] add.u r54.x, r54.x, 1
352[46d0002b_20020000] shl.b r10.w, r0.x, 2
353[202cc02c_00000008] mov.u32u32 r11.x, c2.x
354[202cc02d_00000009] mov.u32u32 r11.y, c2.y
355[00000000_00000000] nop
356[4218182b_002b00d8] (ss)(nop3) add.u r10.w, r54.x, r10.w
357[00000200_00000000] (rpt2)nop
358[c0d6592b_01800016] stg.a.u32 g[r11.x+(r10.w<<2)], r2.w, 1
359[07820000_00000000] prede
360[00000600_00000000] (rpt6)nop
361[429808f8_100c0027] (nop3) cmps.u.lt p0.x, r9.w, c3.x
362[00000200_00000000] (rpt2)nop
363[06820000_00000000] predt
364[46f000d9_2010100e] shr.b r54.y, c3.z, 16
365[465000da_100e00c1] mull.u r54.z, r48.y, c3.z
366[46f000db_201000c1] shr.b r54.w, r48.y, 16
367[465000d9_00d900c1] mull.u r54.y, r48.y, r54.y
368[465000db_00db100e] mull.u r54.w, c3.z, r54.w
369[46d000d9_201000d9] shl.b r54.y, r54.y, 16
370[46d000db_201000db] shl.b r54.w, r54.w, 16
371[421000d9_00da00d9] add.u r54.y, r54.y, r54.z
372[421000db_00d900db] add.u r54.w, r54.w, r54.y
373[421000db_200200db] add.u r54.w, r54.w, 2
374[46d0002e_20020000] shl.b r11.z, r0.x, 2
375[202cc02f_00000008] mov.u32u32 r11.w, c2.x
376[202cc030_00000009] mov.u32u32 r12.x, c2.y
377[00000000_00000000] nop
378[4218182e_002e00db] (ss)(nop3) add.u r11.z, r54.w, r11.z
379[00000200_00000000] (rpt2)nop
380[c0d65f2e_01800012] stg.a.u32 g[r11.w+(r11.z<<2)], r2.y, 1
381[07820000_00000000] prede
382[00000600_00000000] (rpt6)nop
383[429808f8_100c0028] (nop3) cmps.u.lt p0.x, r10.x, c3.x
384[00000200_00000000] (rpt2)nop
385[06820000_00000000] predt
386[46f000dc_2010100e] shr.b r55.x, c3.z, 16
387[465000dd_100e00c1] mull.u r55.y, r48.y, c3.z
388[465000dc_00dc00c1] mull.u r55.x, r48.y, r55.x
389[46d000dc_201000dc] shl.b r55.x, r55.x, 16
390[46f000c1_201000c1] shr.b r48.y, r48.y, 16
391[421000dc_00dd00dc] add.u r55.x, r55.x, r55.y
392[465000c1_00c1100e] mull.u r48.y, c3.z, r48.y
393[46d000c1_201000c1] shl.b r48.y, r48.y, 16
394[421000c1_00dc00c1] add.u r48.y, r48.y, r55.x
395[421000c1_200300c1] add.u r48.y, r48.y, 3
396[46d00031_20020000] shl.b r12.y, r0.x, 2
397[202cc032_00000008] mov.u32u32 r12.z, c2.x
398[202cc033_00000009] mov.u32u32 r12.w, c2.y
399[00000000_00000000] nop
400[42181831_003100c1] (ss)(nop3) add.u r12.y, r48.y, r12.y
401[00000200_00000000] (rpt2)nop
402[c0d66531_0180000e] stg.a.u32 g[r12.z+(r12.y<<2)], r1.w, 1
403[07820000_00000000] prede
404[00000600_00000000] (rpt6)nop
405[429040c0_100d00c6] cmps.u.lt hr48.x, r49.z, c3.y
406[429000fa_100c0005] cmps.u.lt p0.z, r1.y, c3.x
407[42ad18f9_200000c0] (ss)(nop3) cmps.s.ne p0.y, hr48.x, h(0)
408[00000200_00000000] (rpt2)nop
409[00b0a020_00000011] brao !p0.y, !p0.z, #l426
410[46f000c1_2010100e] shr.b r48.y, c3.z, 16
411[465000c2_100e00c6] mull.u r48.z, r49.z, c3.z
412[46f000c3_201000c6] shr.b r48.w, r49.z, 16
413[465000c1_00c100c6] mull.u r48.y, r49.z, r48.y
414[465000c3_00c3100e] mull.u r48.w, c3.z, r48.w
415[46d000c1_201000c1] shl.b r48.y, r48.y, 16
416[46d000c3_201000c3] shl.b r48.w, r48.w, 16
417[421000c1_00c200c1] add.u r48.y, r48.y, r48.z
418[421000c3_00c100c3] add.u r48.w, r48.w, r48.y
419[46d00034_20020000] shl.b r13.x, r0.x, 2
420[202cc035_00000008] mov.u32u32 r13.y, c2.x
421[202cc036_00000009] mov.u32u32 r13.z, c2.y
422[00000000_00000000] nop
423[42181834_003400c3] (ss)(nop3) add.u r13.x, r48.w, r13.x
424[00000200_00000000] (rpt2)nop
425[c0d66b34_01800018] stg.a.u32 g[r13.y+(r13.x<<2)], r3.x, 1
426[4b8808f8_005200c0] l426:
426[4b8808f8_005200c0] (jp)(nop3) and.b p0.x, hr48.x, hr20.z
427[00000200_00000000] (rpt2)nop
428[06820000_00000000] predt
429[46f000c4_2010100e] shr.b r49.x, c3.z, 16
430[465000c5_100e00c6] mull.u r49.y, r49.z, c3.z
431[46f000c7_201000c6] shr.b r49.w, r49.z, 16
432[465000c4_00c400c6] mull.u r49.x, r49.z, r49.x
433[465000c7_00c7100e] mull.u r49.w, c3.z, r49.w
434[46d000c4_201000c4] shl.b r49.x, r49.x, 16
435[46d000c7_201000c7] shl.b r49.w, r49.w, 16
436[421000c4_00c500c4] add.u r49.x, r49.x, r49.y
437[421000c7_00c400c7] add.u r49.w, r49.w, r49.x
438[421000c7_200100c7] add.u r49.w, r49.w, 1
439[46d00037_20020000] shl.b r13.w, r0.x, 2
440[202cc038_00000008] mov.u32u32 r14.x, c2.x
441[202cc039_00000009] mov.u32u32 r14.y, c2.y
442[00000000_00000000] nop
443[42181837_003700c7] (ss)(nop3) add.u r13.w, r49.w, r13.w
444[00000200_00000000] (rpt2)nop
445[c0d67137_01800014] stg.a.u32 g[r14.x+(r13.w<<2)], r2.z, 1
446[07820000_00000000] prede
447[00000600_00000000] (rpt6)nop
448[438808f8_005300c0] (nop3) and.b p0.x, hr48.x, hr20.w
449[00000200_00000000] (rpt2)nop
450[06820000_00000000] predt
451[46f000c8_2010100e] shr.b r50.x, c3.z, 16
452[465000c9_100e00c6] mull.u r50.y, r49.z, c3.z
453[46f000ca_201000c6] shr.b r50.z, r49.z, 16
454[465000c8_00c800c6] mull.u r50.x, r49.z, r50.x
455[465000ca_00ca100e] mull.u r50.z, c3.z, r50.z
456[46d000c8_201000c8] shl.b r50.x, r50.x, 16
457[46d000ca_201000ca] shl.b r50.z, r50.z, 16
458[421000c8_00c900c8] add.u r50.x, r50.x, r50.y
459[421000ca_00c800ca] add.u r50.z, r50.z, r50.x
460[421000ca_200200ca] add.u r50.z, r50.z, 2
461[46d0003a_20020000] shl.b r14.z, r0.x, 2
462[202cc03b_00000008] mov.u32u32 r14.w, c2.x
463[202cc03c_00000009] mov.u32u32 r15.x, c2.y
464[00000000_00000000] nop
465[4218183a_003a00ca] (ss)(nop3) add.u r14.z, r50.z, r14.z
466[00000200_00000000] (rpt2)nop
467[c0d6773a_01800010] stg.a.u32 g[r14.w+(r14.z<<2)], r2.x, 1
468[07820000_00000000] prede
469[00000600_00000000] (rpt6)nop
470[438808f8_005400c0] (nop3) and.b p0.x, hr48.x, hr21.x
471[00000200_00000000] (rpt2)nop
472[06820000_00000000] predt
473[46f000cb_2010100e] shr.b r50.w, c3.z, 16
474[465000cc_100e00c6] mull.u r51.x, r49.z, c3.z
475[465000cb_00cb00c6] mull.u r50.w, r49.z, r50.w
476[46d000cb_201000cb] shl.b r50.w, r50.w, 16
477[46f000c6_201000c6] shr.b r49.z, r49.z, 16
478[421000cb_00cc00cb] add.u r50.w, r50.w, r51.x
479[465000c6_00c6100e] mull.u r49.z, c3.z, r49.z
480[46d000c6_201000c6] shl.b r49.z, r49.z, 16
481[421000c6_00cb00c6] add.u r49.z, r49.z, r50.w
482[421000c6_200300c6] add.u r49.z, r49.z, 3
483[46d00000_20020000] shl.b r0.x, r0.x, 2
484[202cc03d_00000008] mov.u32u32 r15.y, c2.x
485[202cc03e_00000009] mov.u32u32 r15.z, c2.y
486[00000000_00000000] nop
487[42181800_000000c6] (ss)(nop3) add.u r0.x, r49.z, r0.x
488[00000200_00000000] (rpt2)nop
489[c0d67b00_0180000c] stg.a.u32 g[r15.y+(r0.x<<2)], r1.z, 1
490[07820000_00000000] prede
491[08000600_00000000] l491:
491[08000600_00000000] (jp)(rpt6)nop
492[03000000_00000000] end
493[00000000_00000000] nop
494[00000000_00000000] nop
495[00000000_00000000] nop
496[00000000_00000000] nop
497[00000000_00000000] nop
498[00000000_00000000] nop
499[00000000_00000000] nop
500[00000000_00000000] nop
501[00000000_00000000] nop
502[00000000_00000000] nop
503[00000000_00000000] nop
504[00000000_00000000] nop
505[00000000_00000000] nop
506[00000000_00000000] nop
507[00000000_00000000] nop
508[00000000_00000000] nop
509[00000000_00000000] nop
510[00000000_00000000] nop
511[00000000_00000000] nop
