  0[03820000_00000006] shps #l6
  1[02820000_00000005] getone #l6
  2[421000c3_27ff100b] add.u r48.w, c2.w, -1
  3[00001000_00000000] (ss)nop
  4[c7060010_01800186] stc.u32 c[16], r48.w, 1
  5[14021000_00000000] (sy)(ss)shpe
  6[4ed000c0_200600c0] l6:
  6[4ed000c0_200600c0] (jp)shl.b r48.x, r48.x, 6
  7[46d000c1_200100c1] shl.b r48.y, r48.y, 1
  8[429340c8_100b00c1] cmps.u.ge hr50.x, r48.y, c2.w
  9[20244003_00000008] mov.f32f32 r0.w, c2.x
 10[204cc004_00000000] mov.u32u32 r1.x, 0
 11[42101000_000000c0] (ss)add.u r0.x, r48.x, r0.x
 12[42ad00f9_200000c8] (nop2) cmps.s.ne p0.y, hr50.x, h(0)
 13[429b08f8_100a0000] (nop3) cmps.u.ge p0.x, r0.x, c2.z
 14[00000200_00000000] (rpt2)nop
 15[00a00020_000003e0] brao p0.y, p0.x, #l1007
 16[421000c5_200100c1] add.u r49.y, r48.y, 1
 17[204cc0c7_00000000] mov.u32u32 r49.w, 0
 18[42d000c6_101000c5] min.u r49.z, r49.y, c4.x
 19[42100000_00001009] add.u r0.x, c2.y, r0.x
 20[204cc005_00000000] mov.u32u32 r1.y, 0
 21[204cc006_00000000] mov.u32u32 r1.z, 0
 22[429340d0_100800c7] l22:
 22[429340d0_100800c7] cmps.u.ge hr52.x, r49.w, c2.x
 23[42ad18f8_200000d0] (ss)(nop3) cmps.s.ne p0.x, hr52.x, h(0)
 24[00000200_00000000] (rpt2)nop
 25[00800000_000003b6] br p0.x, #l975
 26[46f000c9_20101008] shr.b r50.y, c2.x, 16
 27[465000ca_100800c1] mull.u r50.z, r48.y, c2.x
 28[46f000cb_201000c1] shr.b r50.w, r48.y, 16
 29[465000c9_00c900c1] mull.u r50.y, r48.y, r50.y
 30[465000cb_00cb1008] mull.u r50.w, c2.x, r50.w
 31[46d000c9_201000c9] shl.b r50.y, r50.y, 16
 32[46d000cb_201000cb] shl.b r50.w, r50.w, 16
 33[421000c9_00ca00c9] add.u r50.y, r50.y, r50.z
 34[421000cb_00c900cb] add.u r50.w, r50.w, r50.y
 35[421000cb_00c700cb] add.u r50.w, r50.w, r49.w
 36[46f000cf_201000cb] shr.b r51.w, r50.w, 16
 37[465000cf_00cf2049] mull.u r51.w, 73, r51.w
 38[465000cb_204900cb] mull.u r50.w, r50.w, 73
 39[46d000cf_201000cf] shl.b r51.w, r51.w, 16
 40[421000cf_00cb00cf] add.u r51.w, r51.w, r50.w
 41[46f000cc_20101008] shr.b r51.x, c2.x, 16
 42[465000cd_100800c6] mull.u r51.y, r49.z, c2.x
 43[46f000ce_201000c6] shr.b r51.z, r49.z, 16
 44[465000cc_00cc00c6] mull.u r51.x, r49.z, r51.x
 45[465000ce_00ce1008] mull.u r51.z, c2.x, r51.z
 46[46d000cc_201000cc] shl.b r51.x, r51.x, 16
 47[46d000ce_201000ce] shl.b r51.z, r51.z, 16
 48[421000cc_00cd00cc] add.u r51.x, r51.x, r51.y
 49[421000ce_00cc00ce] add.u r51.z, r51.z, r51.x
 50[421000ce_00c700ce] add.u r51.z, r51.z, r49.w
 51[46f000d0_201000ce] shr.b r52.x, r51.z, 16
 52[465000d0_00d02049] mull.u r52.x, 73, r52.x
 53[465000ce_204900ce] mull.u r51.z, r51.z, 73
 54[46d000d0_201000d0] shl.b r52.x, r52.x, 16
 55[421000d0_00ce00d0] add.u r52.x, r52.x, r51.z
 56[46500007_10080000] mull.u r1.w, r0.x, c2.x
 57[202cc008_00000002] mov.u32u32 r2.x, c0.z
 58[61818007_00070000] madsh.m16 r1.w, r0.x, r0.w, r1.w
 59[202cc009_00000003] mov.u32u32 r2.y, c0.w
 60[61800007_00071008] madsh.m16 r1.w, c2.x, r0.x, r1.w
 61[202cc011_00000004] mov.u32u32 r4.y, c1.x
 62[202cc012_00000005] mov.u32u32 r4.z, c1.y
 63[42101020_200100cf] (ss)add.u r8.x, r51.w, 1
 64[42100007_00c70007] add.u r1.w, r1.w, r49.w
 65[421000c7_200100c7] add.u r49.w, r49.w, 1
 66[42100021_200500cf] add.u r8.y, r51.w, 5
 67[42100027_200100d0] add.u r9.w, r52.x, 1
 68[204cc014_00ff00ff] mov.u32u32 r5.x, 0xff00ff
 69[4650000a_200d0007] mull.u r2.z, r1.w, 13
 70[204cc013_00030003] mov.u32u32 r4.w, 0x30003
 71[6183800a_000a1020] madsh.m16 r2.z, c8.x, r1.w, r2.z
 72[42100028_200500d0] add.u r10.x, r52.x, 5
 73[42100022_200900cf] add.u r8.z, r51.w, 9
 74[42100029_200900d0] add.u r10.y, r52.x, 9
 75[4210000b_2004000a] add.u r2.w, r2.z, 4
 76[42100010_2008000a] add.u r4.x, r2.z, 8
 77[42100023_200d00cf] add.u r8.w, r51.w, 13
 78[c006000c_04c20015] ldg.a.u32 r3.x, g[r2.x+(r2.z<<2)], 4
 79[4210100a_200c000a] (ss)add.u r2.z, r2.z, 12
 80[42100024_201100cf] add.u r9.x, r51.w, 17
 81[4210002a_200d00d0] add.u r10.z, r52.x, 13
 82[4210002b_201100d0] add.u r10.w, r52.x, 17
 83[c0060017_04c20017] ldg.a.u32 r5.w, g[r2.x+(r2.w<<2)], 4
 84[42100025_201500cf] add.u r9.y, r51.w, 21
 85[c006001b_04c20021] ldg.a.u32 r6.w, g[r2.x+(r4.x<<2)], 4
 86[4210002c_201500d0] add.u r11.x, r52.x, 21
 87[42100026_201900cf] add.u r9.z, r51.w, 25
 88[c006001f_01c20015] ldg.a.u32 r7.w, g[r2.x+(r2.z<<2)], 1
 89[c0060046_04c44041] ldg.a.u32 r17.z, g[r4.y+(r8.x<<2)], 4
 90[c006004a_04c4404f] ldg.a.u32 r18.z, g[r4.y+(r9.w<<2)], 4
 91[c0060064_04c44043] ldg.a.u32 r25.x, g[r4.y+(r8.y<<2)], 4
 92[4210002d_201900d0] add.u r11.y, r52.x, 25
 93[4210002e_201d00cf] add.u r11.z, r51.w, 29
 94[4210002f_201d00d0] add.u r11.w, r52.x, 29
 95[42100030_202100cf] add.u r12.x, r51.w, 33
 96[42100031_202100d0] add.u r12.y, r52.x, 33
 97[42100032_202500cf] add.u r12.z, r51.w, 37
 98[42100033_202500d0] add.u r12.w, r52.x, 37
 99[42100034_202900cf] add.u r13.x, r51.w, 41
100[42100035_202900d0] add.u r13.y, r52.x, 41
101[42100036_202d00cf] add.u r13.z, r51.w, 45
102[42100037_202d00d0] add.u r13.w, r52.x, 45
103[42100038_203100cf] add.u r14.x, r51.w, 49
104[42100039_203100d0] add.u r14.y, r52.x, 49
105[4210003a_203500cf] add.u r14.z, r51.w, 53
106[4210003b_203500d0] add.u r14.w, r52.x, 53
107[4210003c_203900cf] add.u r15.x, r51.w, 57
108[4210003d_203900d0] add.u r15.y, r52.x, 57
109[4210003e_203d00cf] add.u r15.z, r51.w, 61
110[4210003f_203d00d0] add.u r15.w, r52.x, 61
111[42100040_204100cf] add.u r16.x, r51.w, 65
112[202cc015_00000000] mov.u32u32 r5.y, c0.x
113[202cc016_00000001] mov.u32u32 r5.z, c0.y
114[42100041_204500cf] add.u r16.y, r51.w, 69
115[200cc042_000000cf] mov.u32u32 r16.z, r51.w
116[42100043_204100d0] add.u r16.w, r52.x, 65
117[42100044_204500d0] add.u r17.x, r52.x, 69
118[200cc045_000000d0] mov.u32u32 r17.y, r52.x
119[5390004e_1021000c] (sy)and.b r19.z, r3.x, c8.y
120[6406040c_00143008] shrm r3.x, 8, r3.x, r5.x
121[4390004f_1021000d] and.b r19.w, r3.y, c8.y
122[6406840d_00143008] shrm r3.y, 8, r3.y, r5.x
123[46d00052_2001004e] shl.b r20.z, r19.z, 1
124[46d00056_2001000c] shl.b r21.z, r3.x, 1
125[46d00053_2001004f] shl.b r20.w, r19.w, 1
126[46d00057_2001000d] shl.b r21.w, r3.y, 1
127[4210004e_0052004e] add.u r19.z, r19.z, r20.z
128[4210000c_0056000c] add.u r3.x, r3.x, r21.z
129[43900050_1021000e] and.b r20.x, r3.z, c8.y
130[200cc001_00000046] mov.u32u32 r0.y, r17.z
131[6427045a_00133008] shrm r22.z, 8, r19.z, r4.w
132[6406045e_00133008] shrm r23.z, 8, r3.x, r4.w
133[4210004f_0053004f] add.u r19.w, r19.w, r20.w
134[4210000d_0057000d] add.u r3.y, r3.y, r21.w
135[6407040e_00143008] shrm r3.z, 8, r3.z, r5.x
136[65af045e_005a3008] shlg r23.z, 8, r23.z, r22.z
137[46d00054_20010050] shl.b r21.x, r20.x, 1
138[6427845b_00133008] shrm r22.w, 8, r19.w, r4.w
139[6406845f_00133008] shrm r23.w, 8, r3.y, r4.w
140[46d00058_2001000e] shl.b r22.x, r3.z, 1
141[66af0062_00046001] dp2acc.mixed.low r24.z, r0.y, r23.z, r1.x
142[200cc001_00000046] mov.u32u32 r0.y, r17.z
143[43900051_1021000f] and.b r20.y, r3.w, c8.y
144[42100050_00540050] add.u r20.x, r20.x, r21.x
145[65af845f_005b3008] shlg r23.w, 8, r23.w, r22.w
146[4210000e_0058000e] add.u r3.z, r3.z, r22.x
147[66af0046_40626001] dp2acc.mixed.high r17.z, r0.y, r23.z, r24.z
148[6407840f_00143008] shrm r3.w, 8, r3.w, r5.x
149[46d00055_20010051] shl.b r21.y, r20.y, 1
150[6428045c_00133008] shrm r23.x, 8, r20.x, r4.w
151[64070460_00133008] shrm r24.x, 8, r3.z, r4.w
152[66af8046_00466047] dp2acc.mixed.low r17.z, r17.w, r23.w, r17.z
153[46d00059_2001000f] shl.b r22.y, r3.w, 1
154[43900068_10210017] and.b r26.x, r5.w, c8.y
155[42100051_00550051] add.u r20.y, r20.y, r21.y
156[65b00460_005c3008] shlg r24.x, 8, r24.x, r23.x
157[66af8047_40466047] dp2acc.mixed.high r17.w, r17.w, r23.w, r17.z
158[4210000f_0059000f] add.u r3.w, r3.w, r22.y
159[640b8417_00143008] shrm r5.w, 8, r5.w, r5.x
160[46d0006c_20010068] shl.b r27.x, r26.x, 1
161[6428845d_00133008] shrm r23.y, 8, r20.y, r4.w
162[66b00047_00476048] dp2acc.mixed.low r17.w, r18.x, r24.x, r17.w
163[64078461_00133008] shrm r24.y, 8, r3.w, r4.w
164[46d00070_20010017] shl.b r28.x, r5.w, 1
165[43900069_10210018] and.b r26.y, r6.x, c8.y
166[42100068_006c0068] add.u r26.x, r26.x, r27.x
167[66b00048_40476048] dp2acc.mixed.high r18.x, r18.x, r24.x, r17.w
168[65b08461_005d3008] shlg r24.y, 8, r24.y, r23.y
169[42100017_00700017] add.u r5.w, r5.w, r28.x
170[640c0418_00143008] shrm r6.x, 8, r6.x, r5.x
171[46d0006d_20010069] shl.b r27.y, r26.y, 1
172[64340474_00133008] shrm r29.x, 8, r26.x, r4.w
173[66b08048_00486049] dp2acc.mixed.low r18.x, r18.y, r24.y, r18.x
174[640b8478_00133008] shrm r30.x, 8, r5.w, r4.w
175[46d00071_20010018] shl.b r28.y, r6.x, 1
176[4390006a_10210019] and.b r26.z, r6.y, c8.y
177[42100069_006d0069] add.u r26.y, r26.y, r27.y
178[66b08049_40486049] dp2acc.mixed.high r18.y, r18.y, r24.y, r18.x
179[65bc0478_00743008] shlg r30.x, 8, r30.x, r29.x
180[42100018_00710018] add.u r6.x, r6.x, r28.y
181[640c8419_00143008] shrm r6.y, 8, r6.y, r5.x
182[46d0006e_2001006a] shl.b r27.z, r26.z, 1
183[64348475_00133008] shrm r29.y, 8, r26.y, r4.w
184[66bc0049_00496064] dp2acc.mixed.low r18.y, r25.x, r30.x, r18.y
185[640c0479_00133008] shrm r30.y, 8, r6.x, r4.w
186[46d00072_20010019] shl.b r28.z, r6.y, 1
187[4210006a_006e006a] add.u r26.z, r26.z, r27.z
188[66bc0064_40496064] dp2acc.mixed.high r25.x, r25.x, r30.x, r18.y
189[65bc8479_00753008] shlg r30.y, 8, r30.y, r29.y
190[42100019_00720019] add.u r6.y, r6.y, r28.z
191[64350476_00133008] shrm r29.z, 8, r26.z, r4.w
192[200cc001_0000004a] mov.u32u32 r0.y, r18.z
193[66bc8064_00646065] dp2acc.mixed.low r25.x, r25.y, r30.y, r25.x
194[640c847a_00133008] shrm r30.z, 8, r6.y, r4.w
195[4390006b_1021001a] and.b r26.w, r6.z, c8.y
196[66af0063_00046001] dp2acc.mixed.low r24.w, r0.y, r23.z, r1.x
197[66bc8065_40646065] dp2acc.mixed.high r25.y, r25.y, r30.y, r25.x
198[65bd047a_00763008] shlg r30.z, 8, r30.z, r29.z
199[640d041a_00143008] shrm r6.z, 8, r6.z, r5.x
200[66af004a_4063604a] dp2acc.mixed.high r18.z, r18.z, r23.z, r24.w
201[46d0006f_2001006b] shl.b r27.w, r26.w, 1
202[66bd0065_00656066] dp2acc.mixed.low r25.y, r25.z, r30.z, r25.y
203[46d00073_2001001a] shl.b r28.w, r6.z, 1
204[66af804a_004a604b] dp2acc.mixed.low r18.z, r18.w, r23.w, r18.z
205[4210006b_006f006b] add.u r26.w, r26.w, r27.w
206[66bd0066_40656066] dp2acc.mixed.high r25.z, r25.z, r30.z, r25.y
207[c0060062_04c44051] ldg.a.u32 r24.z, g[r4.y+(r10.x<<2)], 4
208[4210001a_0073001a] add.u r6.z, r6.z, r28.w
209[66af804b_404a604b] dp2acc.mixed.high r18.w, r18.w, r23.w, r18.z
210[4390007c_1021004e] and.b r31.x, r19.z, c8.y
211[43900052_1021000c] and.b r20.z, r3.x, c8.y
212[4390007d_1021004f] and.b r31.y, r19.w, c8.y
213[66b0004b_004b604c] dp2acc.mixed.low r18.w, r19.x, r24.x, r18.w
214[43900053_1021000d] and.b r20.w, r3.y, c8.y
215[4390007e_10210050] and.b r31.z, r20.x, c8.y
216[43900054_1021000e] and.b r21.x, r3.z, c8.y
217[66b0004c_404b604c] dp2acc.mixed.high r19.x, r19.x, r24.x, r18.w
218[4390007f_10210051] and.b r31.w, r20.y, c8.y
219[43900055_1021000f] and.b r21.y, r3.w, c8.y
220[64358477_00133008] shrm r29.w, 8, r26.w, r4.w
221[66b0804c_004c604d] dp2acc.mixed.low r19.x, r19.y, r24.y, r19.x
222[640d047b_00133008] shrm r30.w, 8, r6.z, r4.w
223[46d00974_2001004e] (rpt1)shl.b r29.x, (r)r19.z, 1
224[66b0804d_404c604d] dp2acc.mixed.high r19.y, r19.y, r24.y, r19.x
225[46d00076_20010050] shl.b r29.z, r20.x, 1
226[46d00008_2001007c] shl.b r2.x, r31.x, 1
227[46d00056_20010052] shl.b r21.z, r20.z, 1
228[46d00009_2001007d] shl.b r2.y, r31.y, 1
229[46d00057_20010053] shl.b r21.w, r20.w, 1
230[46d0000a_2001007e] shl.b r2.z, r31.z, 1
231[46d00058_20010054] shl.b r22.x, r21.x, 1
232[46d0000b_2001007f] shl.b r2.w, r31.w, 1
233[46d00059_20010055] shl.b r22.y, r21.y, 1
234[65bd847b_00773008] shlg r30.w, 8, r30.w, r29.w
235[46d00077_20010051] shl.b r29.w, r20.y, 1
236[42180a4e_0074004e] (rpt2)add.u r19.z, (r)r19.z, (r)r29.x
237[4210007c_0008007c] add.u r31.x, r31.x, r2.x
238[42100052_00560052] add.u r20.z, r20.z, r21.z
239[4210007d_0009007d] add.u r31.y, r31.y, r2.y
240[42100053_00570053] add.u r20.w, r20.w, r21.w
241[4210007e_000a007e] add.u r31.z, r31.z, r2.z
242[42100054_00580054] add.u r21.x, r21.x, r22.x
243[4210007f_000b007f] add.u r31.w, r31.w, r2.w
244[42100055_00590055] add.u r21.y, r21.y, r22.y
245[42100051_00770051] add.u r20.y, r20.y, r29.w
246[66bd8066_00666067] dp2acc.mixed.low r25.z, r25.w, r30.w, r25.z
247[46d00a4a_2001004e] (rpt2)shl.b r18.z, (r)r19.z, 1
248[643e047c_00133008] shrm r31.x, 8, r31.x, r4.w
249[64290452_00133008] shrm r20.z, 8, r20.z, r4.w
250[643e847d_00133008] shrm r31.y, 8, r31.y, r4.w
251[64298453_00133008] shrm r20.w, 8, r20.w, r4.w
252[643f047e_00133008] shrm r31.z, 8, r31.z, r4.w
253[642a0454_00133008] shrm r21.x, 8, r21.x, r4.w
254[643f847f_00133008] shrm r31.w, 8, r31.w, r4.w
255[642a8455_00133008] shrm r21.y, 8, r21.y, r4.w
256[66bd8067_40666067] dp2acc.mixed.high r25.w, r25.w, r30.w, r25.z
257[65a90752_207cb008] (rpt3)shlg r20.z, 8, (r)r20.z, (r)r31.x
258[43900b7c_1021004e] (rpt3)and.b r31.x, (r)r19.z, c8.y
259[42180a4e_004a004e] (rpt2)add.u r19.z, (r)r19.z, (r)r18.z
260[4390005a_10210068] and.b r22.z, r26.x, c8.y
261[4390006c_10210017] and.b r27.x, r5.w, c8.y
262[4390005b_10210069] and.b r22.w, r26.y, c8.y
263[4390006d_10210018] and.b r27.y, r6.x, c8.y
264[46d00946_2001000c] (rpt1)shl.b r17.z, (r)r3.x, 1
265[46d0005e_2001005a] shl.b r23.z, r22.z, 1
266[46d00070_2001006c] shl.b r28.x, r27.x, 1
267[46d0005f_2001005b] shl.b r23.w, r22.w, 1
268[46d00071_2001006d] shl.b r28.y, r27.y, 1
269[4390005c_1021006a] and.b r23.x, r26.z, c8.y
270[4390006e_10210019] and.b r27.z, r6.y, c8.y
271[4390005d_1021006b] and.b r23.y, r26.w, c8.y
272[4390006f_1021001a] and.b r27.w, r6.z, c8.y
273[4218090c_0046000c] (rpt1)add.u r3.x, (r)r3.x, (r)r17.z
274[4210005a_005e005a] add.u r22.z, r22.z, r23.z
275[4210006c_0070006c] add.u r27.x, r27.x, r28.x
276[4210005b_005f005b] add.u r22.w, r22.w, r23.w
277[4210006d_0071006d] add.u r27.y, r27.y, r28.y
278[46d00948_2001000e] (rpt1)shl.b r18.x, (r)r3.z, 1
279[46d00060_2001005c] shl.b r24.x, r23.x, 1
280[76bc004d_004d6062] (sy)dp2acc.mixed.low r19.y, r24.z, r30.x, r19.y
281[46d00072_2001006e] shl.b r28.z, r27.z, 1
282[46d00061_2001005d] shl.b r24.y, r23.y, 1
283[46d00073_2001006f] shl.b r28.w, r27.w, 1
284[66bc0062_404d6062] dp2acc.mixed.high r24.z, r24.z, r30.x, r19.y
285[46d0004d_20010051] shl.b r19.y, r20.y, 1
286[43900956_1021000c] (rpt1)and.b r21.z, (r)r3.x, c8.y
287[66bc8062_00626063] dp2acc.mixed.low r24.z, r24.w, r30.y, r24.z
288[42100051_004d0051] add.u r20.y, r20.y, r19.y
289[642d045a_00133008] shrm r22.z, 8, r22.z, r4.w
290[6436046c_00133008] shrm r27.x, 8, r27.x, r4.w
291[66bc8063_40626063] dp2acc.mixed.high r24.w, r24.w, r30.y, r24.z
292[642d845b_00133008] shrm r22.w, 8, r22.w, r4.w
293[6436846d_00133008] shrm r27.y, 8, r27.y, r4.w
294[46d00008_2001007c] shl.b r2.x, r31.x, 1
295[66bd0063_00636064] dp2acc.mixed.low r24.w, r25.x, r30.z, r24.w
296[46d00009_2001007d] shl.b r2.y, r31.y, 1
297[4218090e_0048000e] (rpt1)add.u r3.z, (r)r3.z, (r)r18.x
298[66bd0064_40636064] dp2acc.mixed.high r25.x, r25.x, r30.z, r24.w
299[4210005c_0060005c] add.u r23.x, r23.x, r24.x
300[4210006e_0072006e] add.u r27.z, r27.z, r28.z
301[4210005d_0061005d] add.u r23.y, r23.y, r24.y
302[66bd8064_00646065] dp2acc.mixed.low r25.x, r25.y, r30.w, r25.x
303[4210006f_0073006f] add.u r27.w, r27.w, r28.w
304[65b6056c_205ab008] (rpt1)shlg r27.x, 8, (r)r27.x, (r)r22.z
305[66bd8065_40646065] dp2acc.mixed.high r25.y, r25.y, r30.w, r25.x
306[c0060078_04c44045] ldg.a.u32 r30.x, g[r4.y+(r8.z<<2)], 4
307[c006004a_04c44053] ldg.a.u32 r18.z, g[r4.y+(r10.y<<2)], 4
308[46d0095a_20010056] (rpt1)shl.b r22.z, (r)r21.z, 1
309[4218097c_0008007c] (rpt1)add.u r31.x, (r)r31.x, (r)r2.x
310[43900958_1021000e] (rpt1)and.b r22.x, (r)r3.z, c8.y
311[642e045c_00133008] shrm r23.x, 8, r23.x, r4.w
312[6437046e_00133008] shrm r27.z, 8, r27.z, r4.w
313[642e845d_00133008] shrm r23.y, 8, r23.y, r4.w
314[6437846f_00133008] shrm r27.w, 8, r27.w, r4.w
315[42180956_005a0056] (rpt1)add.u r21.z, (r)r21.z, (r)r22.z
316[46d0090a_2001007e] (rpt1)shl.b r2.z, (r)r31.z, 1
317[643e057c_0013b008] (rpt1)shrm r31.x, 8, (r)r31.x, r4.w
318[65b7056e_205cb008] (rpt1)shlg r27.z, 8, (r)r27.z, (r)r23.x
319[642b0556_0013b008] (rpt1)shrm r21.z, 8, (r)r21.z, r4.w
320[46d0095c_20010058] (rpt1)shl.b r23.x, (r)r22.x, 1
321[46d0095e_20010068] (rpt1)shl.b r23.z, (r)r26.x, 1
322[4218097e_000a007e] (rpt1)add.u r31.z, (r)r31.z, (r)r2.z
323[65ab0556_207cb008] (rpt1)shlg r21.z, 8, (r)r21.z, (r)r31.x
324[42180958_005c0058] (rpt1)add.u r22.x, (r)r22.x, (r)r23.x
325[46d0097c_20010017] (rpt1)shl.b r31.x, (r)r5.w, 1
326[42180968_005e0068] (rpt1)add.u r26.x, (r)r26.x, (r)r23.z
327[643f057e_0013b008] (rpt1)shrm r31.z, 8, (r)r31.z, r4.w
328[642c0558_0013b008] (rpt1)shrm r22.x, 8, (r)r22.x, r4.w
329[42180917_007c0017] (rpt1)add.u r5.w, (r)r5.w, (r)r31.x
330[46d00960_2001006a] (rpt1)shl.b r24.x, (r)r26.z, 1
331[43900970_10210068] (rpt1)and.b r28.x, (r)r26.x, c8.y
332[65ac0558_207eb008] (rpt1)shlg r22.x, 8, (r)r22.x, (r)r31.z
333[43900908_10210017] (rpt1)and.b r2.x, (r)r5.w, c8.y
334[46d0097e_20010019] (rpt1)shl.b r31.z, (r)r6.y, 1
335[4218096a_0060006a] (rpt1)add.u r26.z, (r)r26.z, (r)r24.x
336[46d00974_20010070] (rpt1)shl.b r29.x, (r)r28.x, 1
337[46d00946_20010008] (rpt1)shl.b r17.z, (r)r2.x, 1
338[42180919_007e0019] (rpt1)add.u r6.y, (r)r6.y, (r)r31.z
339[43900972_1021006a] (rpt1)and.b r28.z, (r)r26.z, c8.y
340[42180970_00740070] (rpt1)add.u r28.x, (r)r28.x, (r)r29.x
341[42180908_00460008] (rpt1)add.u r2.x, (r)r2.x, (r)r17.z
342[4390090a_10210019] (rpt1)and.b r2.z, (r)r6.y, c8.y
343[46d00976_20010072] (rpt1)shl.b r29.z, (r)r28.z, 1
344[64380570_0013b008] (rpt1)shrm r28.x, 8, (r)r28.x, r4.w
345[64040508_0013b008] (rpt1)shrm r2.x, 8, (r)r2.x, r4.w
346[46d00948_2001000a] (rpt1)shl.b r18.x, (r)r2.z, 1
347[42180972_00760072] (rpt1)add.u r28.z, (r)r28.z, (r)r29.z
348[65840508_2070b008] (rpt1)shlg r2.x, 8, (r)r2.x, (r)r28.x
349[4218090a_0048000a] (rpt1)add.u r2.z, (r)r2.z, (r)r18.x
350[46d00970_2001000c] (rpt1)shl.b r28.x, (r)r3.x, 1
351[64390572_0013b008] (rpt1)shrm r28.z, 8, (r)r28.z, r4.w
352[6405050a_0013b008] (rpt1)shrm r2.z, 8, (r)r2.z, r4.w
353[4218090c_0070000c] (rpt1)add.u r3.x, (r)r3.x, (r)r28.x
354[76a90067_00676078] (sy)dp2acc.mixed.low r25.w, r30.x, r20.z, r25.w
355[66a90065_0065604a] dp2acc.mixed.low r25.y, r18.z, r20.z, r25.y
356[4390095a_1021004e] (rpt1)and.b r22.z, (r)r19.z, c8.y
357[66a90078_40676078] dp2acc.mixed.high r30.x, r30.x, r20.z, r25.w
358[66a9004a_4065604a] dp2acc.mixed.high r18.z, r18.z, r20.z, r25.y
359[6585050a_2072b008] (rpt1)shlg r2.z, 8, (r)r2.z, (r)r28.z
360[66a98078_00786079] dp2acc.mixed.low r30.x, r30.y, r20.w, r30.x
361[66a9804a_004a604b] dp2acc.mixed.low r18.z, r18.w, r20.w, r18.z
362[43900974_1021000c] (rpt1)and.b r29.x, (r)r3.x, c8.y
363[66a98079_40786079] dp2acc.mixed.high r30.y, r30.y, r20.w, r30.x
364[66a9804b_404a604b] dp2acc.mixed.high r18.w, r18.w, r20.w, r18.z
365[46d00972_2001000e] (rpt1)shl.b r28.z, (r)r3.z, 1
366[66aa0079_0079607a] dp2acc.mixed.low r30.y, r30.z, r21.x, r30.y
367[66aa004b_004b604c] dp2acc.mixed.low r18.w, r19.x, r21.x, r18.w
368[46d0095e_2001005a] (rpt1)shl.b r23.z, (r)r22.z, 1
369[66aa007a_4079607a] dp2acc.mixed.high r30.z, r30.z, r21.x, r30.y
370[66aa004c_404b604c] dp2acc.mixed.high r19.x, r19.x, r21.x, r18.w
371[46d0097c_20010074] (rpt1)shl.b r31.x, (r)r29.x, 1
372[66aa807a_007a607b] dp2acc.mixed.low r30.z, r30.w, r21.y, r30.z
373[66aa804c_004c604d] dp2acc.mixed.low r19.x, r19.y, r21.y, r19.x
374[4218090e_0072000e] (rpt1)add.u r3.z, (r)r3.z, (r)r28.z
375[66aa807b_407a607b] dp2acc.mixed.high r30.w, r30.w, r21.y, r30.z
376[66aa804d_404c604d] dp2acc.mixed.high r19.y, r19.y, r21.y, r19.x
377[c0060052_04c44047] ldg.a.u32 r20.z, g[r4.y+(r8.w<<2)], 4
378[4390095c_10210050] (rpt1)and.b r23.x, (r)r20.x, c8.y
379[46d00946_20010068] (rpt1)shl.b r17.z, (r)r26.x, 1
380[46d00970_20010017] (rpt1)shl.b r28.x, (r)r5.w, 1
381[4218095a_005e005a] (rpt1)add.u r22.z, (r)r22.z, (r)r23.z
382[42180974_007c0074] (rpt1)add.u r29.x, (r)r29.x, (r)r31.x
383[43900976_1021000e] (rpt1)and.b r29.z, (r)r3.z, c8.y
384[46d00960_2001005c] (rpt1)shl.b r24.x, (r)r23.x, 1
385[42180968_00460068] (rpt1)add.u r26.x, (r)r26.x, (r)r17.z
386[42180917_00700017] (rpt1)add.u r5.w, (r)r5.w, (r)r28.x
387[642d055a_0013b008] (rpt1)shrm r22.z, 8, (r)r22.z, r4.w
388[643a0574_0013b008] (rpt1)shrm r29.x, 8, (r)r29.x, r4.w
389[46d0097e_20010076] (rpt1)shl.b r31.z, (r)r29.z, 1
390[46d00948_2001006a] (rpt1)shl.b r18.x, (r)r26.z, 1
391[46d00972_20010019] (rpt1)shl.b r28.z, (r)r6.y, 1
392[4218095c_0060005c] (rpt1)add.u r23.x, (r)r23.x, (r)r24.x
393[4390097c_10210017] (rpt1)and.b r31.x, (r)r5.w, c8.y
394[65ba0574_205ab008] (rpt1)shlg r29.x, 8, (r)r29.x, (r)r22.z
395[42180976_007e0076] (rpt1)add.u r29.z, (r)r29.z, (r)r31.z
396[4390095a_10210068] (rpt1)and.b r22.z, (r)r26.x, c8.y
397[4218096a_0048006a] (rpt1)add.u r26.z, (r)r26.z, (r)r18.x
398[42180919_00720019] (rpt1)add.u r6.y, (r)r6.y, (r)r28.z
399[642e055c_0013b008] (rpt1)shrm r23.x, 8, (r)r23.x, r4.w
400[46d00946_2001007c] (rpt1)shl.b r17.z, (r)r31.x, 1
401[643b0576_0013b008] (rpt1)shrm r29.z, 8, (r)r29.z, r4.w
402[46d0095e_2001005a] (rpt1)shl.b r23.z, (r)r22.z, 1
403[4390097e_10210019] (rpt1)and.b r31.z, (r)r6.y, c8.y
404[4218097c_0046007c] (rpt1)add.u r31.x, (r)r31.x, (r)r17.z
405[65bb0576_205cb008] (rpt1)shlg r29.z, 8, (r)r29.z, (r)r23.x
406[4218095a_005e005a] (rpt1)add.u r22.z, (r)r22.z, (r)r23.z
407[4390095c_1021006a] (rpt1)and.b r23.x, (r)r26.z, c8.y
408[46d00948_2001007e] (rpt1)shl.b r18.x, (r)r31.z, 1
409[643e057c_0013b008] (rpt1)shrm r31.x, 8, (r)r31.x, r4.w
410[642d055a_0013b008] (rpt1)shrm r22.z, 8, (r)r22.z, r4.w
411[46d00960_2001005c] (rpt1)shl.b r24.x, (r)r23.x, 1
412[46d00b70_2001000c] (rpt3)shl.b r28.x, (r)r3.x, 1
413[4218097e_0048007e] (rpt1)add.u r31.z, (r)r31.z, (r)r18.x
414[65be057c_205ab008] (rpt1)shlg r31.x, 8, (r)r31.x, (r)r22.z
415[4218095c_0060005c] (rpt1)add.u r23.x, (r)r23.x, (r)r24.x
416[46d0095a_2001004e] (rpt1)shl.b r22.z, (r)r19.z, 1
417[46d00962_20010017] (rpt1)shl.b r24.z, (r)r5.w, 1
418[42180b0c_0070000c] (rpt3)add.u r3.x, (r)r3.x, (r)r28.x
419[643f057e_0013b008] (rpt1)shrm r31.z, 8, (r)r31.z, r4.w
420[642e055c_0013b008] (rpt1)shrm r23.x, 8, (r)r23.x, r4.w
421[4218094e_005a004e] (rpt1)add.u r19.z, (r)r19.z, (r)r22.z
422[46d0095a_20010068] (rpt1)shl.b r22.z, (r)r26.x, 1
423[42180917_00620017] (rpt1)add.u r5.w, (r)r5.w, (r)r24.z
424[43900b0c_1021000c] (rpt3)and.b r3.x, (r)r3.x, c8.y
425[65bf057e_205cb008] (rpt1)shlg r31.z, 8, (r)r31.z, (r)r23.x
426[4390094e_1021004e] (rpt1)and.b r19.z, (r)r19.z, c8.y
427[42180968_005a0068] (rpt1)add.u r26.x, (r)r26.x, (r)r22.z
428[46d0095c_20010050] (rpt1)shl.b r23.x, (r)r20.x, 1
429[43901b20_1021001b] (ss)(rpt3)and.b r8.x, (r)r6.w, c8.y
430[43900917_10210017] (rpt1)and.b r5.w, (r)r5.w, c8.y
431[46d00b46_2001000c] (rpt3)shl.b r17.z, (r)r3.x, 1
432[46d0095e_2001004e] (rpt1)shl.b r23.z, (r)r19.z, 1
433[43900968_10210068] (rpt1)and.b r26.x, (r)r26.x, c8.y
434[42180950_005c0050] (rpt1)add.u r20.x, (r)r20.x, (r)r23.x
435[46d0095c_2001006a] (rpt1)shl.b r23.x, (r)r26.z, 1
436[46d00970_20010017] (rpt1)shl.b r28.x, (r)r5.w, 1
437[42180b0c_0046000c] (rpt3)add.u r3.x, (r)r3.x, (r)r17.z
438[4218094e_005e004e] (rpt1)add.u r19.z, (r)r19.z, (r)r23.z
439[43900950_10210050] (rpt1)and.b r20.x, (r)r20.x, c8.y
440[4218096a_005c006a] (rpt1)add.u r26.z, (r)r26.z, (r)r23.x
441[c006005a_04c44055] ldg.a.u32 r22.z, g[r4.y+(r10.z<<2)], 4
442[46d00b46_20010020] (rpt3)shl.b r17.z, (r)r8.x, 1
443[46d0095e_20010068] (rpt1)shl.b r23.z, (r)r26.x, 1
444[42180917_00700017] (rpt1)add.u r5.w, (r)r5.w, (r)r28.x
445[46d00960_20010050] (rpt1)shl.b r24.x, (r)r20.x, 1
446[4390096a_1021006a] (rpt1)and.b r26.z, (r)r26.z, c8.y
447[42180b20_00460020] (rpt3)add.u r8.x, (r)r8.x, (r)r17.z
448[42180968_005e0068] (rpt1)add.u r26.x, (r)r26.x, (r)r23.z
449[640b8517_0013b008] (rpt1)shrm r5.w, 8, (r)r5.w, r4.w
450[42180950_00600050] (rpt1)add.u r20.x, (r)r20.x, (r)r24.x
451[46d00b46_20010020] (rpt3)shl.b r17.z, (r)r8.x, 1
452[64340568_0013b008] (rpt1)shrm r26.x, 8, (r)r26.x, r4.w
453[46d00960_2001006a] (rpt1)shl.b r24.x, (r)r26.z, 1
454[43900966_10210020] (rpt1)and.b r25.z, (r)r8.x, c8.y
455[6410055e_0013b008] (rpt1)shrm r23.z, 8, (r)r8.x, r4.w
456[658b8517_2068b008] (rpt1)shlg r5.w, 8, (r)r5.w, (r)r26.x
457[4218096a_0060006a] (rpt1)add.u r26.z, (r)r26.z, (r)r24.x
458[42180920_00460020] (rpt1)add.u r8.x, (r)r8.x, (r)r17.z
459[43900968_10210022] (rpt1)and.b r26.x, (r)r8.z, c8.y
460[64110560_0013b008] (rpt1)shrm r24.x, 8, (r)r8.z, r4.w
461[42180922_00480022] (rpt1)add.u r8.z, (r)r8.z, (r)r18.x
462[c0060046_04c44049] ldg.a.u32 r17.z, g[r4.y+(r9.x<<2)], 4
463[46d00964_20010019] (rpt1)shl.b r25.x, (r)r6.y, 1
464[640d871b_0014b008] (rpt3)shrm r6.w, 8, (r)r6.w, r5.x
465[6406070c_0013b008] (rpt3)shrm r3.x, 8, (r)r3.x, r4.w
466[6427074e_0013b008] (rpt3)shrm r19.z, 8, (r)r19.z, r4.w
467[42180919_00640019] (rpt1)add.u r6.y, (r)r6.y, (r)r25.x
468[6586070c_204eb008] (rpt3)shlg r3.x, 8, (r)r3.x, (r)r19.z
469[46d00b4e_2001001b] (rpt3)shl.b r19.z, (r)r6.w, 1
470[43900919_10210019] (rpt1)and.b r6.y, (r)r6.y, c8.y
471[42180b1b_004e001b] (rpt3)add.u r6.w, (r)r6.w, (r)r19.z
472[46d00972_20010019] (rpt1)shl.b r28.z, (r)r6.y, 1
473[43900a78_1021001b] (rpt2)and.b r30.x, (r)r6.w, c8.y
474[46d00970_20010066] (rpt1)shl.b r28.x, (r)r25.z, 1
475[42180919_00720019] (rpt1)add.u r6.y, (r)r6.y, (r)r28.z
476[46d00a27_20010078] (rpt2)shl.b r9.w, (r)r30.x, 1
477[46d00972_20010068] (rpt1)shl.b r28.z, (r)r26.x, 1
478[42180966_00700066] (rpt1)add.u r25.z, (r)r25.z, (r)r28.x
479[42180a78_00270078] (rpt2)add.u r30.x, (r)r30.x, (r)r9.w
480[42180968_00720068] (rpt1)add.u r26.x, (r)r26.x, (r)r28.z
481[64330566_0013b008] (rpt1)shrm r25.z, 8, (r)r25.z, r4.w
482[643c0678_0013b008] (rpt2)shrm r30.x, 8, (r)r30.x, r4.w
483[64340568_0013b008] (rpt1)shrm r26.x, 8, (r)r26.x, r4.w
484[65bc0678_2066b008] (rpt2)shlg r30.x, 8, (r)r30.x, (r)r25.z
485[46d00a66_2001001b] (rpt2)shl.b r25.z, (r)r6.w, 1
486[640d8762_0013b008] (rpt3)shrm r24.z, 8, (r)r6.w, r4.w
487[42180a1b_0066001b] (rpt2)add.u r6.w, (r)r6.w, (r)r25.z
488[43900b4e_10210020] (rpt3)and.b r19.z, (r)r8.x, c8.y
489[43900a70_1021001b] (rpt2)and.b r28.x, (r)r6.w, c8.y
490[65b10762_205eb008] (rpt3)shlg r24.z, 8, (r)r24.z, (r)r23.z
491[46d00a27_20010070] (rpt2)shl.b r9.w, (r)r28.x, 1
492[46d00a5e_2001004e] (rpt2)shl.b r23.z, (r)r19.z, 1
493[76b6007b_007b6052] (sy)dp2acc.mixed.low r30.w, r20.z, r27.x, r30.w
494[66b6004d_004d605a] dp2acc.mixed.low r19.y, r22.z, r27.x, r19.y
495[46d00061_20010051] shl.b r24.y, r20.y, 1
496[46d0004a_20010020] shl.b r18.z, r8.x, 1
497[66b60052_407b6052] dp2acc.mixed.high r20.z, r20.z, r27.x, r30.w
498[4390007b_1021001e] and.b r30.w, r7.z, c8.y
499[46d0094b_20010021] (rpt1)shl.b r18.w, (r)r8.y, 1
500[66b68052_00526053] dp2acc.mixed.low r20.z, r20.w, r27.y, r20.z
501[46d0002a_2001007b] shl.b r10.z, r30.w, 1
502[46d00966_2001001b] (rpt1)shl.b r25.z, (r)r6.w, 1
503[66b68053_40526053] dp2acc.mixed.high r20.w, r20.w, r27.y, r20.z
504[4210007b_002a007b] add.u r30.w, r30.w, r10.z
505[46d00068_2001001d] shl.b r26.x, r7.y, 1
506[42100070_00270070] add.u r28.x, r28.x, r9.w
507[66b70053_00536054] dp2acc.mixed.low r20.w, r21.x, r27.z, r20.w
508[643d847b_00133008] shrm r30.w, 8, r30.w, r4.w
509[42180971_00280071] (rpt1)add.u r28.y, (r)r28.y, (r)r10.x
510[66b70054_40536054] dp2acc.mixed.high r21.x, r21.x, r27.z, r20.w
511[65bd847b_00693008] shlg r30.w, 8, r30.w, r26.y
512[46d00069_2001001e] shl.b r26.y, r7.z, 1
513[4210004e_005e004e] add.u r19.z, r19.z, r23.z
514[66b78054_00546055] dp2acc.mixed.low r21.x, r21.y, r27.w, r21.x
515[4210004f_005f004f] add.u r19.w, r19.w, r23.w
516[4210001e_0069001e] add.u r7.z, r7.z, r26.y
517[42100050_00600050] add.u r20.x, r20.x, r24.x
518[66b78055_40546055] dp2acc.mixed.high r21.y, r21.y, r27.w, r21.x
519[66b6005a_404d605a] dp2acc.mixed.high r22.z, r22.z, r27.x, r19.y
520[43900073_1021001e] and.b r28.w, r7.z, c8.y
521[42100051_00610051] add.u r20.y, r20.y, r24.y
522[66ab0055_00556046] dp2acc.mixed.low r21.y, r17.z, r21.z, r21.y
523[46d00069_2001001e] shl.b r26.y, r7.z, 1
524[46d0002a_20010073] shl.b r10.z, r28.w, 1
525[46d0004d_20010023] shl.b r19.y, r8.w, 1
526[66ab0046_40556046] dp2acc.mixed.high r17.z, r17.z, r21.z, r21.y
527[c0060052_04c44057] ldg.a.u32 r20.z, g[r4.y+(r10.w<<2)], 4
528[6435046a_00133008] shrm r26.z, 8, r26.z, r4.w
529[42100073_002a0073] add.u r28.w, r28.w, r10.z
530[6435846b_00133008] shrm r26.w, 8, r26.w, r4.w
531[640c8519_0013b008] (rpt1)shrm r6.y, 8, (r)r6.y, r4.w
532[42180a20_004a0020] (rpt2)add.u r8.x, (r)r8.x, (r)r18.z
533[42180a1b_0066001b] (rpt2)add.u r6.w, (r)r6.w, (r)r25.z
534[64380670_0013b008] (rpt2)shrm r28.x, 8, (r)r28.x, r4.w
535[6427064e_0013b008] (rpt2)shrm r19.z, 8, (r)r19.z, r4.w
536[66b6805a_005a605b] dp2acc.mixed.low r22.z, r22.w, r27.y, r22.z
537[64288451_00133008] shrm r20.y, 8, r20.y, r4.w
538[4210001e_0069001e] add.u r7.z, r7.z, r26.y
539[42100023_004d0023] add.u r8.w, r8.w, r19.y
540[64398473_00133008] shrm r28.w, 8, r28.w, r4.w
541[658c8519_206ab008] (rpt1)shlg r6.y, 8, (r)r6.y, (r)r26.z
542[4390006c_1021001d] and.b r27.x, r7.y, c8.y
543[65b80670_204eb008] (rpt2)shlg r28.x, 8, (r)r28.x, (r)r19.z
544[66b6805b_405a605b] dp2acc.mixed.high r22.w, r22.w, r27.y, r22.z
545[65b98473_00513008] shlg r28.w, 8, r28.w, r20.y
546[4390096a_1021001b] (rpt1)and.b r26.z, (r)r6.w, c8.y
547[43900a4e_10210020] (rpt2)and.b r19.z, (r)r8.x, c8.y
548[4390006d_1021001e] and.b r27.y, r7.z, c8.y
549[43900051_10210023] and.b r20.y, r8.w, c8.y
550[46d00b4a_20010020] (rpt3)shl.b r18.z, (r)r8.x, 1
551[46d00029_2001006c] shl.b r10.y, r27.x, 1
552[46d00927_2001006a] (rpt1)shl.b r9.w, (r)r26.z, 1
553[46d00a5e_2001004e] (rpt2)shl.b r23.z, (r)r19.z, 1
554[46d0002a_2001006d] shl.b r10.z, r27.y, 1
555[46d00061_20010051] shl.b r24.y, r20.y, 1
556[42180b20_004a0020] (rpt3)add.u r8.x, (r)r8.x, (r)r18.z
557[c006004a_04c4404b] ldg.a.u32 r18.z, g[r4.y+(r9.y<<2)], 4
558[4210006c_0029006c] add.u r27.x, r27.x, r10.y
559[4218096a_0027006a] (rpt1)add.u r26.z, (r)r26.z, (r)r9.w
560[42180a4e_005e004e] (rpt2)add.u r19.z, (r)r19.z, (r)r23.z
561[4210006d_002a006d] add.u r27.y, r27.y, r10.z
562[42100051_00610051] add.u r20.y, r20.y, r24.y
563[43900b20_10210020] (rpt3)and.b r8.x, (r)r8.x, c8.y
564[6436046c_00133008] shrm r27.x, 8, r27.x, r4.w
565[6435056a_0013b008] (rpt1)shrm r26.z, 8, (r)r26.z, r4.w
566[6427064e_0013b008] (rpt2)shrm r19.z, 8, (r)r19.z, r4.w
567[6436846d_00133008] shrm r27.y, 8, r27.y, r4.w
568[64288451_00133008] shrm r20.y, 8, r20.y, r4.w
569[65b5076a_204eb008] (rpt3)shlg r26.z, 8, (r)r26.z, (r)r19.z
570[46d00b4e_20010020] (rpt3)shl.b r19.z, (r)r8.x, 1
571[42180b20_004e0020] (rpt3)add.u r8.x, (r)r8.x, (r)r19.z
572[c006004e_04c44059] ldg.a.u32 r19.z, g[r4.y+(r11.x<<2)], 4
573[66b7005b_005b605c] dp2acc.mixed.low r22.w, r23.x, r27.z, r22.w
574[66ab8046_00466047] dp2acc.mixed.low r17.z, r17.w, r21.w, r17.z
575[46d0095e_2001001b] (rpt1)shl.b r23.z, (r)r6.w, 1
576[66b7005c_405b605c] dp2acc.mixed.high r23.x, r23.x, r27.z, r22.w
577[66ab8047_40466047] dp2acc.mixed.high r17.w, r17.w, r21.w, r17.z
578[46d00960_2001001d] (rpt1)shl.b r24.x, (r)r7.y, 1
579[66b7805c_005c605d] dp2acc.mixed.low r23.x, r23.y, r27.w, r23.x
580[66ac0047_00476048] dp2acc.mixed.low r17.w, r18.x, r22.x, r17.w
581[4218091b_005e001b] (rpt1)add.u r6.w, (r)r6.w, (r)r23.z
582[66b7805d_405c605d] dp2acc.mixed.high r23.y, r23.y, r27.w, r23.x
583[66ac0048_40476048] dp2acc.mixed.high r18.x, r18.x, r22.x, r17.w
584[4218091d_0060001d] (rpt1)add.u r7.y, (r)r7.y, (r)r24.x
585[4390001b_1021001b] and.b r6.w, r6.w, c8.y
586[66ac8048_00486049] dp2acc.mixed.low r18.x, r18.y, r22.y, r18.x
587[43900a1c_1021001c] (rpt2)and.b r7.x, (r)r7.x, c8.y
588[66ac8049_40486049] dp2acc.mixed.high r18.y, r18.y, r22.y, r18.x
589[46d00b66_2001001b] (rpt3)shl.b r25.z, (r)r6.w, 1
590[42180b1b_0066001b] (rpt3)add.u r6.w, (r)r6.w, (r)r25.z
591[640f8414_00143008] shrm r5.x, 8, r7.w, r5.x
592[4390001f_1021001f] and.b r7.w, r7.w, c8.y
593[64100420_00133008] shrm r8.x, 8, r8.x, r4.w
594[64110422_00133008] shrm r8.z, 8, r8.z, r4.w
595[46d0006f_20010014] shl.b r27.w, r5.x, 1
596[46d0006e_2001001f] shl.b r27.z, r7.w, 1
597[640d841b_00133008] shrm r6.w, 8, r6.w, r4.w
598[640e841d_00133008] shrm r7.y, 8, r7.y, r4.w
599[42100014_006f0014] add.u r5.x, r5.x, r27.w
600[4210001f_006e001f] add.u r7.w, r7.w, r27.z
601[64118423_00133008] shrm r8.w, 8, r8.w, r4.w
602[640f041e_00133008] shrm r7.z, 8, r7.z, r4.w
603[46d00024_20010014] shl.b r9.x, r5.x, 1
604[46d00010_2001001f] shl.b r4.x, r7.w, 1
605[658d841b_00203008] shlg r6.w, 8, r6.w, r8.x
606[658e841d_00223008] shlg r7.y, 8, r7.y, r8.z
607[640f8401_00133008] shrm r0.y, 8, r7.w, r4.w
608[43900002_1021001f] and.b r0.z, r7.w, c8.y
609[640a0420_00133008] shrm r8.x, 8, r5.x, r4.w
610[43900022_10210014] and.b r8.z, r5.x, c8.y
611[4210001f_0010001f] add.u r7.w, r7.w, r4.x
612[42100014_00240014] add.u r5.x, r5.x, r9.x
613[658f041e_00233008] shlg r7.z, 8, r7.z, r8.w
614[65900420_00013008] shlg r8.x, 8, r8.x, r0.y
615[43900023_1021001f] and.b r8.w, r7.w, c8.y
616[43900029_10210014] and.b r10.y, r5.x, c8.y
617[46d0002a_2001001f] shl.b r10.z, r7.w, 1
618[46d00047_20010014] shl.b r17.w, r5.x, 1
619[46d00028_20010023] shl.b r10.x, r8.w, 1
620[46d0102b_20010029] (ss)shl.b r10.w, r10.y, 1
621[4210001f_002a001f] add.u r7.w, r7.w, r10.z
622[42100014_00470014] add.u r5.x, r5.x, r17.w
623[42100023_00280023] add.u r8.w, r8.w, r10.x
624[42100029_002b0029] add.u r10.y, r10.y, r10.w
625[4390001f_1021001f] and.b r7.w, r7.w, c8.y
626[43900014_10210014] and.b r5.x, r5.x, c8.y
627[64118423_00133008] shrm r8.w, 8, r8.w, r4.w
628[64148429_00133008] shrm r10.y, 8, r10.y, r4.w
629[46d00046_2001001f] shl.b r17.z, r7.w, 1
630[46d00048_20010014] shl.b r18.x, r5.x, 1
631[64108421_00133008] shrm r8.y, 8, r8.y, r4.w
632[65948429_00233008] shlg r10.y, 8, r10.y, r8.w
633[4210001f_0046001f] add.u r7.w, r7.w, r17.z
634[42100014_00480014] add.u r5.x, r5.x, r18.x
635[640e041c_00133008] shrm r7.x, 8, r7.x, r4.w
636[46d00027_20010022] shl.b r9.w, r8.z, 1
637[640f841f_00133008] shrm r7.w, 8, r7.w, r4.w
638[640a0414_00133008] shrm r5.x, 8, r5.x, r4.w
639[658e041c_00213008] shlg r7.x, 8, r7.x, r8.y
640[46d00021_20010002] shl.b r8.y, r0.z, 1
641[42100022_00270022] add.u r8.z, r8.z, r9.w
642[658a0c14_001f3008] (nop1) shlg r5.x, 8, r5.x, r7.w
643[42100002_00210002] add.u r0.z, r0.z, r8.y
644[64110422_0013b008] (nop2) shrm r8.z, 8, r8.z, r4.w
645[64010402_00133008] shrm r0.z, 8, r0.z, r4.w
646[76ab005d_005d6052] (sy)dp2acc.mixed.low r23.y, r20.z, r21.z, r23.y
647[66840849_0049604a] (nop1) dp2acc.mixed.low r18.y, r18.z, r2.x, r18.y
648[65910422_00023008] shlg r8.z, 8, r8.z, r0.z
649[66ab0052_405d6052] dp2acc.mixed.high r20.z, r20.z, r21.z, r23.y
650[6684004a_4049e04a] (nop2) dp2acc.mixed.high r18.z, r18.z, r2.x, r18.y
651[66ab8052_00526053] dp2acc.mixed.low r20.z, r20.w, r21.w, r20.z
652[6684804a_004ae04b] (nop2) dp2acc.mixed.low r18.z, r18.w, r2.y, r18.z
653[66ab8053_40526053] dp2acc.mixed.high r20.w, r20.w, r21.w, r20.z
654[6684804b_404ae04b] (nop2) dp2acc.mixed.high r18.w, r18.w, r2.y, r18.z
655[66ac0053_00536054] dp2acc.mixed.low r20.w, r21.x, r22.x, r20.w
656[6685004b_004be04c] (nop2) dp2acc.mixed.low r18.w, r19.x, r2.z, r18.w
657[66ac0054_40536054] dp2acc.mixed.high r21.x, r21.x, r22.x, r20.w
658[6685004c_404be04c] (nop2) dp2acc.mixed.high r19.x, r19.x, r2.z, r18.w
659[66ac8054_00546055] dp2acc.mixed.low r21.x, r21.y, r22.y, r21.x
660[6685804c_004ce04d] (nop2) dp2acc.mixed.low r19.x, r19.y, r2.w, r19.x
661[66ac8055_40546055] dp2acc.mixed.high r21.y, r21.y, r22.y, r21.x
662[6685804d_404ce04d] (nop2) dp2acc.mixed.high r19.y, r19.y, r2.w, r19.x
663[66840855_0055e04e] (nop3) dp2acc.mixed.low r21.y, r19.z, r2.x, r21.y
664[6684004e_4055604e] dp2acc.mixed.high r19.z, r19.z, r2.x, r21.y
665[c0060052_04c4404d] ldg.a.u32 r20.z, g[r4.y+(r9.z<<2)], 4
666[c0060056_04c4405b] ldg.a.u32 r21.z, g[r4.y+(r11.y<<2)], 4
667[c006005a_04c4405d] ldg.a.u32 r22.z, g[r4.y+(r11.z<<2)], 4
668[c006005e_04c4405f] ldg.a.u32 r23.z, g[r4.y+(r11.w<<2)], 4
669[c0060066_04c44061] ldg.a.u32 r25.z, g[r4.y+(r12.x<<2)], 4
670[00000200_00000000] (rpt2)nop
671[6684884e_004ee04f] (nop3) dp2acc.mixed.low r19.z, r19.w, r2.y, r19.z
672[6684884f_404ee04f] (nop3) dp2acc.mixed.high r19.w, r19.w, r2.y, r19.z
673[6685084f_004fe050] (nop3) dp2acc.mixed.low r19.w, r20.x, r2.z, r19.w
674[66850850_404fe050] (nop3) dp2acc.mixed.high r20.x, r20.x, r2.z, r19.w
675[66858850_0050e051] (nop3) dp2acc.mixed.low r20.x, r20.y, r2.w, r20.x
676[66858051_40506051] dp2acc.mixed.high r20.y, r20.y, r2.w, r20.x
677[76ba004d_004de052] (sy)(nop2) dp2acc.mixed.low r19.y, r20.z, r29.x, r19.y
678[66ba0051_00516056] dp2acc.mixed.low r20.y, r21.z, r29.x, r20.y
679[66ba0052_404de052] (nop2) dp2acc.mixed.high r20.z, r20.z, r29.x, r19.y
680[66ba0056_40516056] dp2acc.mixed.high r21.z, r21.z, r29.x, r20.y
681[66ba8052_0052e053] (nop2) dp2acc.mixed.low r20.z, r20.w, r29.y, r20.z
682[66ba8056_00566057] dp2acc.mixed.low r21.z, r21.w, r29.y, r21.z
683[66ba8053_4052e053] (nop2) dp2acc.mixed.high r20.w, r20.w, r29.y, r20.z
684[66ba8057_40566057] dp2acc.mixed.high r21.w, r21.w, r29.y, r21.z
685[66bb0053_0053e054] (nop2) dp2acc.mixed.low r20.w, r21.x, r29.z, r20.w
686[66bb0057_00576058] dp2acc.mixed.low r21.w, r22.x, r29.z, r21.w
687[66bb0054_4053e054] (nop2) dp2acc.mixed.high r21.x, r21.x, r29.z, r20.w
688[66bb0058_40576058] dp2acc.mixed.high r22.x, r22.x, r29.z, r21.w
689[66bb8054_0054e055] (nop2) dp2acc.mixed.low r21.x, r21.y, r29.w, r21.x
690[66bb8058_00586059] dp2acc.mixed.low r22.x, r22.y, r29.w, r22.x
691[66bb8055_4054e055] (nop2) dp2acc.mixed.high r21.y, r21.y, r29.w, r21.x
692[66bb8059_40586059] dp2acc.mixed.high r22.y, r22.y, r29.w, r22.x
693[c0060074_04c44063] ldg.a.u32 r29.x, g[r4.y+(r12.y<<2)], 4
694[66be0055_0055e05a] (nop2) dp2acc.mixed.low r21.y, r22.z, r31.x, r21.y
695[66be0059_0059605e] dp2acc.mixed.low r22.y, r23.z, r31.x, r22.y
696[66be005a_4055e05a] (nop2) dp2acc.mixed.high r22.z, r22.z, r31.x, r21.y
697[66be005e_4059605e] dp2acc.mixed.high r23.z, r23.z, r31.x, r22.y
698[66be805a_005ae05b] (nop2) dp2acc.mixed.low r22.z, r22.w, r31.y, r22.z
699[66be805e_005e605f] dp2acc.mixed.low r23.z, r23.w, r31.y, r23.z
700[66be805b_405ae05b] (nop2) dp2acc.mixed.high r22.w, r22.w, r31.y, r22.z
701[66be805f_405e605f] dp2acc.mixed.high r23.w, r23.w, r31.y, r23.z
702[66bf005b_005be05c] (nop2) dp2acc.mixed.low r22.w, r23.x, r31.z, r22.w
703[66bf005f_005f6060] dp2acc.mixed.low r23.w, r24.x, r31.z, r23.w
704[66bf005c_405be05c] (nop2) dp2acc.mixed.high r23.x, r23.x, r31.z, r22.w
705[66bf0060_405f6060] dp2acc.mixed.high r24.x, r24.x, r31.z, r23.w
706[66bf805c_005ce05d] (nop2) dp2acc.mixed.low r23.x, r23.y, r31.w, r23.x
707[66bf8060_00606061] dp2acc.mixed.low r24.x, r24.y, r31.w, r24.x
708[66bf805d_405ce05d] (nop2) dp2acc.mixed.high r23.y, r23.y, r31.w, r23.x
709[66bf8061_40606061] dp2acc.mixed.high r24.y, r24.y, r31.w, r24.x
710[c006007c_04c44065] ldg.a.u32 r31.x, g[r4.y+(r12.z<<2)], 4
711[c0060008_04c44067] ldg.a.u32 r2.x, g[r4.y+(r12.w<<2)], 4
712[6686085d_005de066] (nop3) dp2acc.mixed.low r23.y, r25.z, r3.x, r23.y
713[66860866_405de066] (nop3) dp2acc.mixed.high r25.z, r25.z, r3.x, r23.y
714[66868866_0066e067] (nop3) dp2acc.mixed.low r25.z, r25.w, r3.y, r25.z
715[66868867_4066e067] (nop3) dp2acc.mixed.high r25.w, r25.w, r3.y, r25.z
716[66870867_0067e068] (nop3) dp2acc.mixed.low r25.w, r26.x, r3.z, r25.w
717[66870868_4067e068] (nop3) dp2acc.mixed.high r26.x, r26.x, r3.z, r25.w
718[66878868_0068e069] (nop3) dp2acc.mixed.low r26.x, r26.y, r3.w, r26.x
719[66878069_40686069] dp2acc.mixed.high r26.y, r26.y, r3.w, r26.x
720[76860061_0061e074] (sy)(nop2) dp2acc.mixed.low r24.y, r29.x, r3.x, r24.y
721[668b8069_0069607c] dp2acc.mixed.low r26.y, r31.x, r5.w, r26.y
722[66860074_4061e074] (nop2) dp2acc.mixed.high r29.x, r29.x, r3.x, r24.y
723[668b807c_4069607c] dp2acc.mixed.high r31.x, r31.x, r5.w, r26.y
724[66868074_0074e075] (nop2) dp2acc.mixed.low r29.x, r29.y, r3.y, r29.x
725[668c007c_007c607d] dp2acc.mixed.low r31.x, r31.y, r6.x, r31.x
726[66868075_4074e075] (nop2) dp2acc.mixed.high r29.y, r29.y, r3.y, r29.x
727[668c007d_407c607d] dp2acc.mixed.high r31.y, r31.y, r6.x, r31.x
728[66870075_0075e076] (nop2) dp2acc.mixed.low r29.y, r29.z, r3.z, r29.y
729[668c807d_007d607e] dp2acc.mixed.low r31.y, r31.z, r6.y, r31.y
730[66870076_4075e076] (nop2) dp2acc.mixed.high r29.z, r29.z, r3.z, r29.y
731[668c807e_407d607e] dp2acc.mixed.high r31.z, r31.z, r6.y, r31.y
732[66878076_0076e077] (nop2) dp2acc.mixed.low r29.z, r29.w, r3.w, r29.z
733[668d007e_007e607f] dp2acc.mixed.low r31.z, r31.w, r6.z, r31.z
734[66878077_40766077] dp2acc.mixed.high r29.w, r29.w, r3.w, r29.z
735[c006000c_04c44069] ldg.a.u32 r3.x, g[r4.y+(r13.x<<2)], 4
736[00000100_00000000] (rpt1)nop
737[668d007f_407e607f] dp2acc.mixed.high r31.w, r31.w, r6.z, r31.z
738[668b8877_0077e008] (nop3) dp2acc.mixed.low r29.w, r2.x, r5.w, r29.w
739[668b8808_4077e008] (nop3) dp2acc.mixed.high r2.x, r2.x, r5.w, r29.w
740[668c0808_0008e009] (nop3) dp2acc.mixed.low r2.x, r2.y, r6.x, r2.x
741[668c0809_4008e009] (nop3) dp2acc.mixed.high r2.y, r2.y, r6.x, r2.x
742[668c8809_0009e00a] (nop3) dp2acc.mixed.low r2.y, r2.z, r6.y, r2.y
743[668c880a_4009e00a] (nop3) dp2acc.mixed.high r2.z, r2.z, r6.y, r2.y
744[668d080a_000ae00b] (nop3) dp2acc.mixed.low r2.z, r2.w, r6.z, r2.z
745[668d000b_400a600b] dp2acc.mixed.high r2.w, r2.w, r6.z, r2.z
746[c0060017_04c4406b] ldg.a.u32 r5.w, g[r4.y+(r13.y<<2)], 4
747[c0060023_04c4406d] ldg.a.u32 r8.w, g[r4.y+(r13.z<<2)], 4
748[c006002a_04c4406f] ldg.a.u32 r10.z, g[r4.y+(r13.w<<2)], 4
749[c006002e_04c44071] ldg.a.u32 r11.z, g[r4.y+(r14.x<<2)], 4
750[00001000_00000000] (ss)nop
751[c0060032_04c44073] ldg.a.u32 r12.z, g[r4.y+(r14.y<<2)], 4
752[00001000_00000000] (ss)nop
753[c0060036_04c44075] ldg.a.u32 r13.z, g[r4.y+(r14.z<<2)], 4
754[c0060046_04c44077] ldg.a.u32 r17.z, g[r4.y+(r14.w<<2)], 4
755[c006004a_04c44079] ldg.a.u32 r18.z, g[r4.y+(r15.x<<2)], 4
756[c006004e_04c4407b] ldg.a.u32 r19.z, g[r4.y+(r15.y<<2)], 4
757[c0060052_04c4407d] ldg.a.u32 r20.z, g[r4.y+(r15.z<<2)], 4
758[c0060056_04c4407f] ldg.a.u32 r21.z, g[r4.y+(r15.w<<2)], 4
759[c006005a_04c44081] ldg.a.u32 r22.z, g[r4.y+(r16.x<<2)], 4
760[c006005e_04c44083] ldg.a.u32 r23.z, g[r4.y+(r16.y<<2)], 4
761[76b1007f_007f600c] (sy)dp2acc.mixed.low r31.w, r3.x, r24.z, r31.w
762[200cc0d1_0000005a] mov.u32u32 r52.y, r22.z
763[200cc0d2_0000005b] mov.u32u32 r52.z, r22.w
764[200cc0d3_0000005c] mov.u32u32 r52.w, r23.x
765[200cc0d4_0000005d] mov.u32u32 r53.x, r23.y
766[200cc0d5_0000005e] mov.u32u32 r53.y, r23.z
767[200cc0d6_0000005f] mov.u32u32 r53.z, r23.w
768[200cc0d7_00000060] mov.u32u32 r53.w, r24.x
769[200cc0d8_00000061] mov.u32u32 r54.x, r24.y
770[66b1000b_000b6017] dp2acc.mixed.low r2.w, r5.w, r24.z, r2.w
771[66b1000c_407f600c] dp2acc.mixed.high r3.x, r3.x, r24.z, r31.w
772[200cc001_0000002a] mov.u32u32 r0.y, r10.z
773[00000000_00000000] nop
774[66b10017_400b6017] dp2acc.mixed.high r5.w, r5.w, r24.z, r2.w
775[c0060062_01c5400f] ldg.a.u32 r24.z, g[r5.y+(r1.w<<2)], 1
776[66b1800c_000c600d] dp2acc.mixed.low r3.x, r3.y, r24.w, r3.x
777[46d010cc_201000d1] (ss)shl.b r51.x, r52.y, 16
778[471000cd_201000d1] ashr.b r51.y, r52.y, 16
779[471000ce_201000cc] ashr.b r51.z, r51.x, 16
780[421000cc_00cd00ce] add.u r51.x, r51.z, r51.y
781[471000ce_201000d2] ashr.b r51.z, r52.z, 16
782[46d000cd_201000d2] shl.b r51.y, r52.z, 16
783[471000cf_201000cd] ashr.b r51.w, r51.y, 16
784[421000cd_00ce00cf] add.u r51.y, r51.w, r51.z
785[471000cf_201000d3] ashr.b r51.w, r52.w, 16
786[46d000ce_201000d3] shl.b r51.z, r52.w, 16
787[471000d0_201000ce] ashr.b r52.x, r51.z, 16
788[421000ce_00cf00d0] add.u r51.z, r52.x, r51.w
789[471000d0_201000d4] ashr.b r52.x, r53.x, 16
790[46d000cf_201000d4] shl.b r51.w, r53.x, 16
791[471000d1_201000cf] ashr.b r52.y, r51.w, 16
792[421000cf_00d000d1] add.u r51.w, r52.y, r52.x
793[471000d1_201000d5] ashr.b r52.y, r53.y, 16
794[46d000d0_201000d5] shl.b r52.x, r53.y, 16
795[471000d2_201000d0] ashr.b r52.z, r52.x, 16
796[421000d0_00d100d2] add.u r52.x, r52.z, r52.y
797[471000d2_201000d6] ashr.b r52.z, r53.z, 16
798[46d000d1_201000d6] shl.b r52.y, r53.z, 16
799[471000d3_201000d1] ashr.b r52.w, r52.y, 16
800[421000d1_00d200d3] add.u r52.y, r52.w, r52.z
801[471000d3_201000d7] ashr.b r52.w, r53.w, 16
802[46d000d2_201000d7] shl.b r52.z, r53.w, 16
803[471000d4_201000d2] ashr.b r53.x, r52.z, 16
804[421000d2_00d300d4] add.u r52.z, r53.x, r52.w
805[471000d4_201000d8] ashr.b r53.x, r54.x, 16
806[46d000d3_201000d8] shl.b r52.w, r54.x, 16
807[471000d5_201000d3] ashr.b r53.y, r52.w, 16
808[421800d3_00d400d5] (nop2) add.u r52.w, r53.y, r53.x
809[66b18017_00176018] dp2acc.mixed.low r5.w, r6.x, r24.w, r5.w
810[66b1800d_400ce00d] (nop2) dp2acc.mixed.high r3.y, r3.y, r24.w, r3.x
811[66b18018_40176018] dp2acc.mixed.high r6.x, r6.x, r24.w, r5.w
812[c0060063_01c44085] ldg.a.u32 r24.w, g[r4.y+(r16.z<<2)], 1
813[66b2000d_000de00e] (nop2) dp2acc.mixed.low r3.y, r3.z, r25.x, r3.y
814[66b20018_00186019] dp2acc.mixed.low r6.x, r6.y, r25.x, r6.x
815[66b2000e_400de00e] (nop2) dp2acc.mixed.high r3.z, r3.z, r25.x, r3.y
816[66b20019_40186019] dp2acc.mixed.high r6.y, r6.y, r25.x, r6.x
817[66b2800e_000ee00f] (nop2) dp2acc.mixed.low r3.z, r3.w, r25.y, r3.z
818[66b28019_0019601a] dp2acc.mixed.low r6.y, r6.z, r25.y, r6.y
819[66b2800f_400ee00f] (nop2) dp2acc.mixed.high r3.w, r3.w, r25.y, r3.z
820[66b2801a_4019601a] dp2acc.mixed.high r6.z, r6.z, r25.y, r6.y
821[c0060064_04c44087] ldg.a.u32 r25.x, g[r4.y+(r16.w<<2)], 4
822[66bc000f_000fe023] (nop2) dp2acc.mixed.low r3.w, r8.w, r30.x, r3.w
823[66bc001a_001a6001] dp2acc.mixed.low r6.z, r0.y, r30.x, r6.z
824[200cc001_0000002a] mov.u32u32 r0.y, r10.z
825[66bc0023_400fe023] (nop2) dp2acc.mixed.high r8.w, r8.w, r30.x, r3.w
826[66bc002a_401a6001] dp2acc.mixed.high r10.z, r0.y, r30.x, r6.z
827[66bc8023_00236024] dp2acc.mixed.low r8.w, r9.x, r30.y, r8.w
828[200cc001_0000002e] mov.u32u32 r0.y, r11.z
829[00000000_00000000] nop
830[66bc802a_002a602b] dp2acc.mixed.low r10.z, r10.w, r30.y, r10.z
831[66bc8024_4023e024] (nop2) dp2acc.mixed.high r9.x, r9.x, r30.y, r8.w
832[66bc802b_402a602b] dp2acc.mixed.high r10.w, r10.w, r30.y, r10.z
833[66bd0024_0024e025] (nop2) dp2acc.mixed.low r9.x, r9.y, r30.z, r9.x
834[66bd002b_002b602c] dp2acc.mixed.low r10.w, r11.x, r30.z, r10.w
835[66bd0025_4024e025] (nop2) dp2acc.mixed.high r9.y, r9.y, r30.z, r9.x
836[66bd002c_402b602c] dp2acc.mixed.high r11.x, r11.x, r30.z, r10.w
837[66bd8025_0025e026] (nop2) dp2acc.mixed.low r9.y, r9.z, r30.w, r9.y
838[66bd802c_002c602d] dp2acc.mixed.low r11.x, r11.y, r30.w, r11.x
839[66bd8026_4025e026] (nop2) dp2acc.mixed.high r9.z, r9.z, r30.w, r9.y
840[66bd802d_402c602d] dp2acc.mixed.high r11.y, r11.y, r30.w, r11.x
841[66b80026_00266001] dp2acc.mixed.low r9.z, r0.y, r28.x, r9.z
842[200cc001_0000002e] mov.u32u32 r0.y, r11.z
843[00000000_00000000] nop
844[66b8082d_002d6032] (nop1) dp2acc.mixed.low r11.y, r12.z, r28.x, r11.y
845[66b8082e_40266001] (nop1) dp2acc.mixed.high r11.z, r0.y, r28.x, r9.z
846[66b80832_402d6032] (nop1) dp2acc.mixed.high r12.z, r12.z, r28.x, r11.y
847[66b8882e_002e602f] (nop1) dp2acc.mixed.low r11.z, r11.w, r28.y, r11.z
848[66b88832_00326033] (nop1) dp2acc.mixed.low r12.z, r12.w, r28.y, r12.z
849[66b8882f_402e602f] (nop1) dp2acc.mixed.high r11.w, r11.w, r28.y, r11.z
850[66b88833_40326033] (nop1) dp2acc.mixed.high r12.w, r12.w, r28.y, r12.z
851[66b9082f_002f6030] (nop1) dp2acc.mixed.low r11.w, r12.x, r28.z, r11.w
852[66b90833_00336034] (nop1) dp2acc.mixed.low r12.w, r13.x, r28.z, r12.w
853[66b90830_402f6030] (nop1) dp2acc.mixed.high r12.x, r12.x, r28.z, r11.w
854[66b90834_40336034] (nop1) dp2acc.mixed.high r13.x, r13.x, r28.z, r12.w
855[66b98830_00306031] (nop1) dp2acc.mixed.low r12.x, r12.y, r28.w, r12.x
856[66b98834_00346035] (nop1) dp2acc.mixed.low r13.x, r13.y, r28.w, r13.x
857[66b98831_40306031] (nop1) dp2acc.mixed.high r12.y, r12.y, r28.w, r12.x
858[66b98835_40346035] (nop1) dp2acc.mixed.high r13.y, r13.y, r28.w, r13.x
859[66b50831_00316036] (nop1) dp2acc.mixed.low r12.y, r13.z, r26.z, r12.y
860[66b50835_00356046] (nop1) dp2acc.mixed.low r13.y, r17.z, r26.z, r13.y
861[66b50836_40316036] (nop1) dp2acc.mixed.high r13.z, r13.z, r26.z, r12.y
862[66b50846_40356046] (nop1) dp2acc.mixed.high r17.z, r17.z, r26.z, r13.y
863[66b58836_00366037] (nop1) dp2acc.mixed.low r13.z, r13.w, r26.w, r13.z
864[66b58846_00466047] (nop1) dp2acc.mixed.low r17.z, r17.w, r26.w, r17.z
865[66b58837_40366037] (nop1) dp2acc.mixed.high r13.w, r13.w, r26.w, r13.z
866[66b58047_40466047] dp2acc.mixed.high r17.w, r17.w, r26.w, r17.z
867[c0060068_04c44089] ldg.a.u32 r26.x, g[r4.y+(r17.x<<2)], 4
868[00000000_00000000] nop
869[66b60837_00376038] (nop1) dp2acc.mixed.low r13.w, r14.x, r27.x, r13.w
870[66b60847_00476048] (nop1) dp2acc.mixed.low r17.w, r18.x, r27.x, r17.w
871[66b60838_40376038] (nop1) dp2acc.mixed.high r14.x, r14.x, r27.x, r13.w
872[66b60048_40476048] dp2acc.mixed.high r18.x, r18.x, r27.x, r17.w
873[c006006c_01c4408b] ldg.a.u32 r27.x, g[r4.y+(r17.y<<2)], 1
874[00000000_00000000] nop
875[66b68838_00386039] (nop1) dp2acc.mixed.low r14.x, r14.y, r27.y, r14.x
876[66b68848_00486049] (nop1) dp2acc.mixed.low r18.x, r18.y, r27.y, r18.x
877[66b68839_40386039] (nop1) dp2acc.mixed.high r14.y, r14.y, r27.y, r14.x
878[66b68849_40486049] (nop1) dp2acc.mixed.high r18.y, r18.y, r27.y, r18.x
879[668d8839_0039604a] (nop1) dp2acc.mixed.low r14.y, r18.z, r6.w, r14.y
880[668d8849_0049604e] (nop1) dp2acc.mixed.low r18.y, r19.z, r6.w, r18.y
881[668d884a_4039604a] (nop1) dp2acc.mixed.high r18.z, r18.z, r6.w, r14.y
882[668d884e_4049604e] (nop1) dp2acc.mixed.high r19.z, r19.z, r6.w, r18.y
883[668e084a_004a604b] (nop1) dp2acc.mixed.low r18.z, r18.w, r7.x, r18.z
884[668e084e_004e604f] (nop1) dp2acc.mixed.low r19.z, r19.w, r7.x, r19.z
885[668e084b_404a604b] (nop1) dp2acc.mixed.high r18.w, r18.w, r7.x, r18.z
886[668e084f_404e604f] (nop1) dp2acc.mixed.high r19.w, r19.w, r7.x, r19.z
887[668e884b_004b604c] (nop1) dp2acc.mixed.low r18.w, r19.x, r7.y, r18.w
888[668e884f_004f6050] (nop1) dp2acc.mixed.low r19.w, r20.x, r7.y, r19.w
889[668e884c_404b604c] (nop1) dp2acc.mixed.high r19.x, r19.x, r7.y, r18.w
890[668e8850_404f6050] (nop1) dp2acc.mixed.high r20.x, r20.x, r7.y, r19.w
891[668f084c_004c604d] (nop1) dp2acc.mixed.low r19.x, r19.y, r7.z, r19.x
892[668f0850_00506051] (nop1) dp2acc.mixed.low r20.x, r20.y, r7.z, r20.x
893[668f084d_404c604d] (nop1) dp2acc.mixed.high r19.y, r19.y, r7.z, r19.x
894[668f0851_40506051] (nop1) dp2acc.mixed.high r20.y, r20.y, r7.z, r20.x
895[6690084d_004d6052] (nop1) dp2acc.mixed.low r19.y, r20.z, r8.x, r19.y
896[66900851_00516056] (nop1) dp2acc.mixed.low r20.y, r21.z, r8.x, r20.y
897[66900852_404d6052] (nop1) dp2acc.mixed.high r20.z, r20.z, r8.x, r19.y
898[66900856_40516056] (nop1) dp2acc.mixed.high r21.z, r21.z, r8.x, r20.y
899[66910852_00526053] (nop1) dp2acc.mixed.low r20.z, r20.w, r8.z, r20.z
900[66910856_00566057] (nop1) dp2acc.mixed.low r21.z, r21.w, r8.z, r21.z
901[66910853_40526053] (nop1) dp2acc.mixed.high r20.w, r20.w, r8.z, r20.z
902[66910857_40566057] (nop1) dp2acc.mixed.high r21.w, r21.w, r8.z, r21.z
903[66948853_00536054] (nop1) dp2acc.mixed.low r20.w, r21.x, r10.y, r20.w
904[66948857_00576058] (nop1) dp2acc.mixed.low r21.w, r22.x, r10.y, r21.w
905[66948854_40536054] (nop1) dp2acc.mixed.high r21.x, r21.x, r10.y, r20.w
906[66948858_40576058] (nop1) dp2acc.mixed.high r22.x, r22.x, r10.y, r21.w
907[668a0854_00546055] (nop1) dp2acc.mixed.low r21.x, r21.y, r5.x, r21.x
908[668a0858_00586059] (nop1) dp2acc.mixed.low r22.x, r22.y, r5.x, r22.x
909[668a0855_40546055] (nop1) dp2acc.mixed.high r21.y, r21.y, r5.x, r21.x
910[668a0859_40586059] (nop1) dp2acc.mixed.high r22.y, r22.y, r5.x, r22.x
911[42581855_00cc0055] (ss)(nop3) sub.u r21.y, r21.y, r51.x
912[42580855_00cd0055] (nop3) sub.u r21.y, r21.y, r51.y
913[42580855_00ce0055] (nop3) sub.u r21.y, r21.y, r51.z
914[42580855_00cf0055] (nop3) sub.u r21.y, r21.y, r51.w
915[42580855_00d00055] (nop3) sub.u r21.y, r21.y, r52.x
916[42580855_00d10055] (nop3) sub.u r21.y, r21.y, r52.y
917[42580855_00d20055] (nop3) sub.u r21.y, r21.y, r52.z
918[42580855_00d30055] (nop3) sub.u r21.y, r21.y, r52.w
919[20144055_00000055] cov.s32f32 r21.y, r21.y
920[300cc0d9_00000064] (sy)mov.u32u32 r54.y, r25.x
921[200cc0da_00000065] mov.u32u32 r54.z, r25.y
922[200cc0db_00000066] mov.u32u32 r54.w, r25.z
923[200cc0dc_00000067] mov.u32u32 r55.x, r25.w
924[200cc0c8_00000068] mov.u32u32 r50.x, r26.x
925[200cc0c9_00000069] mov.u32u32 r50.y, r26.y
926[200cc0ca_0000006a] mov.u32u32 r50.z, r26.z
927[200cc0cb_0000006b] mov.u32u32 r50.w, r26.w
928[40700063_00630062] mul.f r24.w, r24.z, r24.w
929[40780062_006c0062] (nop2) mul.f r24.z, r24.z, r27.x
930[63b18006_00060055] mad.f32 r1.z, r21.y, r24.w, r1.z
931[46d010d4_201000d9] (ss)shl.b r53.x, r54.y, 16
932[471000cc_201000d9] ashr.b r51.x, r54.y, 16
933[471000d4_201000d4] ashr.b r53.x, r53.x, 16
934[421000cc_00cc00d4] add.u r51.x, r53.x, r51.x
935[46d000d5_201000da] shl.b r53.y, r54.z, 16
936[471000cd_201000da] ashr.b r51.y, r54.z, 16
937[471000d5_201000d5] ashr.b r53.y, r53.y, 16
938[421000cd_00cd00d5] add.u r51.y, r53.y, r51.y
939[46d000d6_201000db] shl.b r53.z, r54.w, 16
940[471000ce_201000db] ashr.b r51.z, r54.w, 16
941[471000d6_201000d6] ashr.b r53.z, r53.z, 16
942[421000ce_00ce00d6] add.u r51.z, r53.z, r51.z
943[46d000d7_201000dc] shl.b r53.w, r55.x, 16
944[471000cf_201000dc] ashr.b r51.w, r55.x, 16
945[471000d7_201000d7] ashr.b r53.w, r53.w, 16
946[421000cf_00cf00d7] add.u r51.w, r53.w, r51.w
947[46d000d0_201000c8] shl.b r52.x, r50.x, 16
948[471000d4_201000c8] ashr.b r53.x, r50.x, 16
949[471000d8_201000d0] ashr.b r54.x, r52.x, 16
950[421000dc_00d400d8] add.u r55.x, r54.x, r53.x
951[46d000d1_201000c9] shl.b r52.y, r50.y, 16
952[471000d5_201000c9] ashr.b r53.y, r50.y, 16
953[471000d9_201000d1] ashr.b r54.y, r52.y, 16
954[421000dd_00d500d9] add.u r55.y, r54.y, r53.y
955[46d000d2_201000ca] shl.b r52.z, r50.z, 16
956[471000d6_201000ca] ashr.b r53.z, r50.z, 16
957[471000da_201000d2] ashr.b r54.z, r52.z, 16
958[421000de_00d600da] add.u r55.z, r54.z, r53.z
959[46d000d3_201000cb] shl.b r52.w, r50.w, 16
960[471000d7_201000cb] ashr.b r53.w, r50.w, 16
961[471000db_201000d3] ashr.b r54.w, r52.w, 16
962[421000df_00d700db] add.u r55.w, r54.w, r53.w
963[42581859_00cc0059] (ss)(nop3) sub.u r22.y, r22.y, r51.x
964[42580859_00cd0059] (nop3) sub.u r22.y, r22.y, r51.y
965[42580859_00ce0059] (nop3) sub.u r22.y, r22.y, r51.z
966[42580859_00cf0059] (nop3) sub.u r22.y, r22.y, r51.w
967[42580859_00dc0059] (nop3) sub.u r22.y, r22.y, r55.x
968[42580859_00dd0059] (nop3) sub.u r22.y, r22.y, r55.y
969[42580859_00de0059] (nop3) sub.u r22.y, r22.y, r55.z
970[42580859_00df0059] (nop3) sub.u r22.y, r22.y, r55.w
971[20144059_00000059] cov.s32f32 r22.y, r22.y
972[00000200_00000000] (rpt2)nop
973[63b10005_00050059] mad.f32 r1.y, r22.y, r24.z, r1.y
974[01000000_fffffc48] jump #l22
975[46f000c0_2010100c] l975:
975[46f000c0_2010100c] shr.b r48.x, c3.x, 16
976[465000c2_100c00c1] mull.u r48.z, r48.y, c3.x
977[465000c0_00c000c1] mull.u r48.x, r48.y, r48.x
978[46d000c0_201000c0] shl.b r48.x, r48.x, 16
979[46f000c1_201000c1] shr.b r48.y, r48.y, 16
980[421000c0_00c200c0] add.u r48.x, r48.x, r48.z
981[465000c1_00c1100c] mull.u r48.y, c3.x, r48.y
982[46d000c1_201000c1] shl.b r48.y, r48.y, 16
983[421000c1_00c000c1] add.u r48.y, r48.y, r48.x
984[429040c6_100b00c5] cmps.u.lt hr49.z, r49.y, c2.w
985[202cc06d_00000006] mov.u32u32 r27.y, c1.z
986[202cc06e_00000007] mov.u32u32 r27.z, c1.w
987[4210106f_000000c1] (ss)add.u r27.w, r48.y, r0.x
988[42ad08f8_200000c6] (nop3) cmps.s.ne p0.x, hr49.z, h(0)
989[00000100_00000000] (rpt1)nop
990[c0d6db6f_0180000c] stg.a.u32 g[r27.y+(r27.w<<2)], r1.z, 1
991[00000000_00000000] nop
992[00900000_0000000f] br !p0.x, #l1007
993[46f000c4_2010100c] shr.b r49.x, c3.x, 16
994[465000c6_100c00c5] mull.u r49.z, r49.y, c3.x
995[465000c4_00c400c5] mull.u r49.x, r49.y, r49.x
996[46d000c4_201000c4] shl.b r49.x, r49.x, 16
997[46f000c5_201000c5] shr.b r49.y, r49.y, 16
998[421000c4_00c600c4] add.u r49.x, r49.x, r49.z
999[465000c5_00c5100c] mull.u r49.y, c3.x, r49.y
1000[46d000c5_201000c5] shl.b r49.y, r49.y, 16
1001[421000c5_00c400c5] add.u r49.y, r49.y, r49.x
1002[202cc070_00000006] mov.u32u32 r28.x, c1.z
1003[202cc071_00000007] mov.u32u32 r28.y, c1.w
1004[42181800_000000c5] (ss)(nop3) add.u r0.x, r49.y, r0.x
1005[00000200_00000000] (rpt2)nop
1006[c0d6e100_0180000a] stg.a.u32 g[r28.x+(r0.x<<2)], r1.y, 1
1007[0b000000_00000000] l1007:
1007[0b000000_00000000] (jp)end
1008[00000000_00000000] nop
1009[00000000_00000000] nop
1010[00000000_00000000] nop
1011[00000000_00000000] nop
1012[00000000_00000000] nop
1013[00000000_00000000] nop
1014[00000000_00000000] nop
1015[00000000_00000000] nop
1016[00000000_00000000] nop
1017[00000000_00000000] nop
1018[00000000_00000000] nop
1019[00000000_00000000] nop
1020[00000000_00000000] nop
1021[00000000_00000000] nop
1022[00000000_00000000] nop
1023[00000000_00000000] nop
