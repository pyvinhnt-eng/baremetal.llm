  0[03820000_00000006] shps #l6
  1[02820000_00000005] getone #l6
  2[46f000c3_2002100b] shr.b r48.w, c2.w, 2
  3[00001000_00000000] (ss)nop
  4[c7060010_01800186] stc.u32 c[16], r48.w, 1
  5[14021000_00000000] (sy)(ss)shpe
  6[4ed000c0_200600c0] l6:
  6[4ed000c0_200600c0] (jp)shl.b r48.x, r48.x, 6
  7[20244003_0000000a] mov.f32f32 r0.w, c2.z
  8[204cc004_00000000] mov.u32u32 r1.x, 0
  9[42181800_000000c0] (ss)(nop3) add.u r0.x, r48.x, r0.x
 10[46d80805_20020000] (nop3) shl.b r1.y, r0.x, 2
 11[429808f9_100c0005] (nop3) cmps.u.lt p0.y, r1.y, c3.x
 12[00000200_00000000] (rpt2)nop
 13[00b00000_000000b9] br !p0.y, #l198
 14[42100000_00001010] add.u r0.x, c4.x, r0.x
 15[204cc006_00000000] mov.u32u32 r1.z, 0
 16[204cc00a_00000000] mov.u32u32 r2.z, 0
 17[204cc009_00000000] mov.u32u32 r2.y, 0
 18[204cc008_00000000] mov.u32u32 r2.x, 0
 19[204cc007_00000000] mov.u32u32 r1.w, 0
 20[200cc0c4_00000006] l20:
 20[200cc0c4_00000006] mov.u32u32 r49.x, r1.z
 21[429350ca_100a00c4] (ss)cmps.u.ge hr50.z, r49.x, c2.z
 22[42ad18f9_200000ca] (ss)(nop3) cmps.s.ne p0.y, hr50.z, h(0)
 23[00000200_00000000] (rpt2)nop
 24[00a00000_0000008e] br p0.y, #l166
 25[46d000c4_200300c4] shl.b r49.x, r49.x, 3
 26[4650000b_100a0000] mull.u r2.w, r0.x, c2.z
 27[202cc00c_00000006] mov.u32u32 r3.x, c1.z
 28[202cc00d_00000007] mov.u32u32 r3.y, c1.w
 29[202cc012_00000004] mov.u32u32 r4.z, c1.x
 30[202cc013_00000005] mov.u32u32 r4.w, c1.y
 31[6181800b_000b0000] madsh.m16 r2.w, r0.x, r0.w, r2.w
 32[42101018_200400c4] (ss)add.u r6.x, r49.x, 4
 33[6180000b_000b100a] madsh.m16 r2.w, c2.z, r0.x, r2.w
 34[202cc014_00000000] mov.u32u32 r5.x, c0.x
 35[c006000e_04c3300d] ldg.a.u32 r3.z, g[r3.x+(r1.z<<5)], 4
 36[202cc015_00000001] mov.u32u32 r5.y, c0.y
 37[202cc016_00000002] mov.u32u32 r5.z, c0.z
 38[4210000b_0006000b] add.u r2.w, r2.w, r1.z
 39[202cc017_00000003] mov.u32u32 r5.w, c0.w
 40[c0060022_04c30031] ldg.a.u32 r8.z, g[r3.x+(r6.x<<2)], 4
 41[c0060026_02c4900d] ldg.a.u32 r9.z, g[r4.z+(r1.z<<3)], 2
 42[200cc001_0000000a] mov.u32u32 r0.y, r2.z
 43[42100019_20010006] add.u r6.y, r1.z, 1
 44[46d0001a_2005000b] shl.b r6.z, r2.w, 5
 45[00001100_00000000] (ss)(rpt1)nop
 46[c0060012_04c52017] ldg.a.u32 r4.z, g[r5.x+(r2.w<<4)], 4
 47[200cc002_00000019] mov.u32u32 r0.z, r6.y
 48[4210001b_2010001a] add.u r6.w, r6.z, 16
 49[4210001c_2004001a] add.u r7.x, r6.z, 4
 50[4210001d_2014001a] add.u r7.y, r6.z, 20
 51[00001000_00000000] (ss)nop
 52[c006000a_04c58035] ldg.a.u32 r2.z, g[r5.z+(r6.z<<2)], 4
 53[4210001e_2008001a] add.u r7.z, r6.z, 8
 54[4210001f_2018001a] add.u r7.w, r6.z, 24
 55[42100020_200c001a] add.u r8.x, r6.z, 12
 56[42100021_201c001a] add.u r8.y, r6.z, 28
 57[00001000_00000000] (ss)nop
 58[c0060018_04c58037] ldg.a.u32 r6.x, g[r5.z+(r6.w<<2)], 4
 59[200cc006_00000002] mov.u32u32 r1.z, r0.z
 60[300cc0c6_00000027] (sy)mov.u32u32 r49.z, r9.w
 61[40700b12_00260012] (rpt3)mul.f r4.z, (r)r4.z, r9.z
 62[200cd027_0000000e] (ss)mov.u32u32 r9.w, r3.z
 63[46d808c6_200700c6] (nop3) shl.b r49.z, r49.z, 7
 64[66850026_00046027] dp2acc.mixed.low r9.z, r9.w, r2.z, r1.x
 65[200cc027_0000000e] mov.u32u32 r9.w, r3.z
 66[00000200_00000000] (rpt2)nop
 67[6685080a_4026e027] (nop3) dp2acc.mixed.high r2.z, r9.w, r2.z, r9.z
 68[6685880a_000ae00f] (nop3) dp2acc.mixed.low r2.z, r3.w, r2.w, r2.z
 69[6685880b_400ae00f] (nop3) dp2acc.mixed.high r2.w, r3.w, r2.w, r2.z
 70[6686080b_000be010] (nop3) dp2acc.mixed.low r2.w, r4.x, r3.x, r2.w
 71[6686080c_400be010] (nop3) dp2acc.mixed.high r3.x, r4.x, r3.x, r2.w
 72[6686880c_000ce011] (nop3) dp2acc.mixed.low r3.x, r4.y, r3.y, r3.x
 73[6686880d_400ce011] (nop3) dp2acc.mixed.high r3.y, r4.y, r3.y, r3.x
 74[668c080d_000de022] (nop3) dp2acc.mixed.low r3.y, r8.z, r6.x, r3.y
 75[668c0818_400de022] (nop3) dp2acc.mixed.high r6.x, r8.z, r6.x, r3.y
 76[668c8818_0018e023] (nop3) dp2acc.mixed.low r6.x, r8.w, r6.y, r6.x
 77[668c8819_4018e023] (nop3) dp2acc.mixed.high r6.y, r8.w, r6.y, r6.x
 78[668d0819_0019e024] (nop3) dp2acc.mixed.low r6.y, r9.x, r6.z, r6.y
 79[668d081a_4019e024] (nop3) dp2acc.mixed.high r6.z, r9.x, r6.z, r6.y
 80[668d881a_001ae025] (nop3) dp2acc.mixed.low r6.z, r9.y, r6.w, r6.z
 81[668d881b_401ae025] (nop3) dp2acc.mixed.high r6.w, r9.y, r6.w, r6.z
 82[4258181b_00c6001b] (ss)(nop3) sub.u r6.w, r6.w, r49.z
 83[2014401b_0000001b] cov.s32f32 r6.w, r6.w
 84[00000200_00000000] (rpt2)nop
 85[6389000a_0001001b] mad.f32 r2.z, r6.w, r4.z, r0.y
 86[c0060018_04c58039] ldg.a.u32 r6.x, g[r5.z+(r7.x<<2)], 4
 87[00000200_00000000] (rpt2)nop
 88[200cc001_0000000a] mov.u32u32 r0.y, r2.z
 89[c006000a_04c5803b] ldg.a.u32 r2.z, g[r5.z+(r7.y<<2)], 4
 90[200cd01d_0000000e] (ss)mov.u32u32 r7.y, r3.z
 91[00000200_00000000] (rpt2)nop
 92[768c001c_0004601d] (sy)dp2acc.mixed.low r7.x, r7.y, r6.x, r1.x
 93[200cc01d_0000000e] mov.u32u32 r7.y, r3.z
 94[00000200_00000000] (rpt2)nop
 95[668c0818_401ce01d] (nop3) dp2acc.mixed.high r6.x, r7.y, r6.x, r7.x
 96[668c8818_0018e00f] (nop3) dp2acc.mixed.low r6.x, r3.w, r6.y, r6.x
 97[668c8819_4018e00f] (nop3) dp2acc.mixed.high r6.y, r3.w, r6.y, r6.x
 98[668d0819_0019e010] (nop3) dp2acc.mixed.low r6.y, r4.x, r6.z, r6.y
 99[668d081a_4019e010] (nop3) dp2acc.mixed.high r6.z, r4.x, r6.z, r6.y
100[668d881a_001ae011] (nop3) dp2acc.mixed.low r6.z, r4.y, r6.w, r6.z
101[668d881b_401ae011] (nop3) dp2acc.mixed.high r6.w, r4.y, r6.w, r6.z
102[6685081b_001be022] (nop3) dp2acc.mixed.low r6.w, r8.z, r2.z, r6.w
103[6685080a_401be022] (nop3) dp2acc.mixed.high r2.z, r8.z, r2.z, r6.w
104[6685880a_000ae023] (nop3) dp2acc.mixed.low r2.z, r8.w, r2.w, r2.z
105[6685880b_400ae023] (nop3) dp2acc.mixed.high r2.w, r8.w, r2.w, r2.z
106[6686080b_000be024] (nop3) dp2acc.mixed.low r2.w, r9.x, r3.x, r2.w
107[6686080c_400be024] (nop3) dp2acc.mixed.high r3.x, r9.x, r3.x, r2.w
108[6686880c_000ce025] (nop3) dp2acc.mixed.low r3.x, r9.y, r3.y, r3.x
109[6686880d_400ce025] (nop3) dp2acc.mixed.high r3.y, r9.y, r3.y, r3.x
110[4258080d_00c6000d] (nop3) sub.u r3.y, r3.y, r49.z
111[2014400d_0000000d] cov.s32f32 r3.y, r3.y
112[00000200_00000000] (rpt2)nop
113[63898009_0009000d] mad.f32 r2.y, r3.y, r4.w, r2.y
114[c006000a_04c5803d] ldg.a.u32 r2.z, g[r5.z+(r7.z<<2)], 4
115[c0060018_04c5803f] ldg.a.u32 r6.x, g[r5.z+(r7.w<<2)], 4
116[00001000_00000000] (ss)nop
117[c006001d_04c58041] ldg.a.u32 r7.y, g[r5.z+(r8.x<<2)], 4
118[200cc013_0000000e] mov.u32u32 r4.w, r3.z
119[00000200_00000000] (rpt2)nop
120[7685001c_00046013] (sy)dp2acc.mixed.low r7.x, r4.w, r2.z, r1.x
121[200cc013_0000000e] mov.u32u32 r4.w, r3.z
122[668e8012_0004e00e] (nop2) dp2acc.mixed.low r4.z, r3.z, r7.y, r1.x
123[6685000a_401c6013] dp2acc.mixed.high r2.z, r4.w, r2.z, r7.x
124[668e800e_4012e00e] (nop2) dp2acc.mixed.high r3.z, r3.z, r7.y, r4.z
125[6685800a_000a600f] dp2acc.mixed.low r2.z, r3.w, r2.w, r2.z
126[668f000e_000ee00f] (nop2) dp2acc.mixed.low r3.z, r3.w, r7.z, r3.z
127[6685800b_400a600f] dp2acc.mixed.high r2.w, r3.w, r2.w, r2.z
128[668f000f_400ee00f] (nop2) dp2acc.mixed.high r3.w, r3.w, r7.z, r3.z
129[6686000b_000b6010] dp2acc.mixed.low r2.w, r4.x, r3.x, r2.w
130[668f800f_000fe010] (nop2) dp2acc.mixed.low r3.w, r4.x, r7.w, r3.w
131[6686000c_400b6010] dp2acc.mixed.high r3.x, r4.x, r3.x, r2.w
132[668f8010_400fe010] (nop2) dp2acc.mixed.high r4.x, r4.x, r7.w, r3.w
133[6686800c_000c6011] dp2acc.mixed.low r3.x, r4.y, r3.y, r3.x
134[66900010_0010e011] (nop2) dp2acc.mixed.low r4.x, r4.y, r8.x, r4.x
135[6686800d_400c6011] dp2acc.mixed.high r3.y, r4.y, r3.y, r3.x
136[66900011_4010e011] (nop2) dp2acc.mixed.high r4.y, r4.y, r8.x, r4.x
137[668c080d_000de022] (nop3) dp2acc.mixed.low r3.y, r8.z, r6.x, r3.y
138[668c0018_400d6022] dp2acc.mixed.high r6.x, r8.z, r6.x, r3.y
139[c006000a_04c58043] ldg.a.u32 r2.z, g[r5.z+(r8.y<<2)], 4
140[00000200_00000000] (rpt2)nop
141[668c8818_0018e023] (nop3) dp2acc.mixed.low r6.x, r8.w, r6.y, r6.x
142[668c8819_4018e023] (nop3) dp2acc.mixed.high r6.y, r8.w, r6.y, r6.x
143[668d0819_0019e024] (nop3) dp2acc.mixed.low r6.y, r9.x, r6.z, r6.y
144[668d081a_4019e024] (nop3) dp2acc.mixed.high r6.z, r9.x, r6.z, r6.y
145[668d881a_001ae025] (nop3) dp2acc.mixed.low r6.z, r9.y, r6.w, r6.z
146[668d881b_401ae025] (nop3) dp2acc.mixed.high r6.w, r9.y, r6.w, r6.z
147[4258081b_00c6001b] (nop3) sub.u r6.w, r6.w, r49.z
148[2014401b_0000001b] cov.s32f32 r6.w, r6.w
149[00000200_00000000] (rpt2)nop
150[638a0008_0008001b] mad.f32 r2.x, r6.w, r5.x, r2.x
151[76850811_0011e022] (sy)(nop3) dp2acc.mixed.low r4.y, r8.z, r2.z, r4.y
152[66850022_40116022] dp2acc.mixed.high r8.z, r8.z, r2.z, r4.y
153[200cc00a_00000001] mov.u32u32 r2.z, r0.y
154[00000100_00000000] (rpt1)nop
155[66858822_0022e023] (nop3) dp2acc.mixed.low r8.z, r8.w, r2.w, r8.z
156[66858823_4022e023] (nop3) dp2acc.mixed.high r8.w, r8.w, r2.w, r8.z
157[66860823_0023e024] (nop3) dp2acc.mixed.low r8.w, r9.x, r3.x, r8.w
158[66860824_4023e024] (nop3) dp2acc.mixed.high r9.x, r9.x, r3.x, r8.w
159[66868824_0024e025] (nop3) dp2acc.mixed.low r9.x, r9.y, r3.y, r9.x
160[66868825_4024e025] (nop3) dp2acc.mixed.high r9.y, r9.y, r3.y, r9.x
161[42580825_00c60025] (nop3) sub.u r9.y, r9.y, r49.z
162[20144025_00000025] cov.s32f32 r9.y, r9.y
163[00000200_00000000] (rpt2)nop
164[638a8007_00070025] mad.f32 r1.w, r9.y, r5.y, r1.w
165[01000000_ffffff6f] jump #l20
166[202cc013_00000008] l166:
166[202cc013_00000008] mov.u32u32 r4.w, c2.x
167[202cc014_00000009] mov.u32u32 r5.x, c2.y
168[42100015_20010005] add.u r5.y, r1.y, 1
169[42100016_20020005] add.u r5.z, r1.y, 2
170[42100805_20030005] (nop1) add.u r1.y, r1.y, 3
171[429008f8_100c0015] (nop1) cmps.u.lt p0.x, r5.y, c3.x
172[c0d62700_01802014] stg.a.u32 g[r4.w+(r0.x<<4)], r2.z, 1
173[00000400_00000000] (rpt4)nop
174[06820000_00000000] predt
175[202cc017_00000008] mov.u32u32 r5.w, c2.x
176[202cc018_00000009] mov.u32u32 r6.x, c2.y
177[00000500_00000000] (rpt5)nop
178[c0d62f00_01802212] stg.a.u32 g[r5.w+(((r0.x<<2)+1)<<2)], r2.y, 1
179[07820000_00000000] prede
180[00000600_00000000] (rpt6)nop
181[429808f8_100c0016] (nop3) cmps.u.lt p0.x, r5.z, c3.x
182[00000200_00000000] (rpt2)nop
183[06820000_00000000] predt
184[202cc019_00000008] mov.u32u32 r6.y, c2.x
185[202cc01a_00000009] mov.u32u32 r6.z, c2.y
186[00000500_00000000] (rpt5)nop
187[c0d63300_01802410] stg.a.u32 g[r6.y+(((r0.x<<2)+2)<<2)], r2.x, 1
188[07820000_00000000] prede
189[00000600_00000000] (rpt6)nop
190[429808f8_100c0005] (nop3) cmps.u.lt p0.x, r1.y, c3.x
191[00000200_00000000] (rpt2)nop
192[06820000_00000000] predt
193[202cc01b_00000008] mov.u32u32 r6.w, c2.x
194[202cc01c_00000009] mov.u32u32 r7.x, c2.y
195[00000500_00000000] (rpt5)nop
196[c0d63700_0180260e] stg.a.u32 g[r6.w+(((r0.x<<2)+3)<<2)], r1.w, 1
197[07820000_00000000] prede
198[08000600_00000000] l198:
198[08000600_00000000] (jp)(rpt6)nop
199[03000000_00000000] end
200[00000000_00000000] nop
201[00000000_00000000] nop
202[00000000_00000000] nop
203[00000000_00000000] nop
204[00000000_00000000] nop
205[00000000_00000000] nop
206[00000000_00000000] nop
207[00000000_00000000] nop
