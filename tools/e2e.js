const {chromium}=require('/home/claude/build/node_modules/playwright');
const U='http://127.0.0.1:8099/';
const ok=(c,m)=>{console.log((c?'PASS ':'FAIL ')+m);if(!c)process.exitCode=1;};
(async()=>{
const b=await chromium.launch({executablePath:'/usr/bin/google-chrome',args:['--no-sandbox']});
const mk=async(w=1280)=>{const ctx=await b.newContext({viewport:{width:w,height:900}});const p=await ctx.newPage();p.errs=[];
 p.on('pageerror',e=>p.errs.push(e.message));p.on('console',m=>m.type()==='error'&&!/Failed to load resource|ERR_/.test(m.text())&&p.errs.push(m.text()));
 await p.route(/^https?:\/\/(?!127\.0\.0\.1)/,r=>r.abort());return {ctx,p};};
const click=async(p,sel)=>{await p.locator(sel).first().click({force:true});await p.waitForTimeout(300);};
const A=await mk(),B=await mk(),S=await mk();
await A.p.goto(U);await A.p.waitForTimeout(900);
ok(await A.p.locator('[data-action="add"]').count()>=7,'buyer melihat menu dari server');
// buyer A checkout tunai
await click(A.p,'[data-action="add"][data-id="menu-1"]');
await click(A.p,'[data-action="open-cart"]');await click(A.p,'#cartDialog [data-action="qty"][data-id="menu-1"][data-value="1"]');
await A.p.fill('[data-input="buyer-name"]','Siti Aminah');await click(A.p,'[data-action="payment"][data-value="Tunai"]');
await click(A.p,'[data-action="checkout"]');await A.p.waitForTimeout(500);
ok(await A.p.locator('#receiptDialog[open]').count()===1,'struk tampil setelah checkout (nomor dari server)');
ok((await A.p.locator('#receiptBody').innerText()).includes('Siti Aminah')&&(await A.p.locator('#receiptBody').innerText()).includes('30.000'),'struk memuat nama dan total Rp 30.000 dari server');
await A.p.evaluate(()=>document.querySelectorAll('dialog[open]').forEach(d=>d.close()));
// pembeli B tidak melihat pesanan A
await B.p.goto(U);await B.p.waitForTimeout(800);await click(B.p,'[data-action="buyer-tab"][data-value="orders"]');
ok(!(await B.p.locator('main, body').first().innerText()).includes('Siti Aminah'),'pembeli lain tidak melihat pesanan A');
// penjual: harus login
await S.p.goto(U);await S.p.waitForTimeout(800);
await click(S.p,'[data-action="mode"][data-value="seller"]');
ok(await S.p.locator('#authScreen:not([hidden])').count()===1,'area penjual meminta login');
await S.p.fill('#loginUser','penjual');await S.p.fill('#loginPass','salah');await S.p.locator('#loginForm button[type=submit]').click();await S.p.waitForTimeout(700);
ok((await S.p.locator('#loginError').innerText()).includes('salah'),'kata sandi salah ditolak');
await S.p.fill('#loginPass','rahasia-123');await S.p.locator('#loginForm button[type=submit]').click();await S.p.waitForTimeout(1500);
ok(await S.p.locator('#authScreen[hidden]').count()===1,'login benar menutup layar login');
ok(await S.p.locator('[data-action="status"][data-id="CGO-1"]').count()>=1,'penjual melihat pesanan CGO-1');
ok(!(await S.p.evaluate(()=>document.cookie)).includes('jajanku_session'),'cookie sesi tidak terbaca JavaScript');
for(const st of ['Sedang Disiapkan','Siap Diambil','Selesai']){await click(S.p,`[data-action="status"][data-id="CGO-1"][data-value="${st}"]`);}
await S.p.screenshot({path:'/home/claude/sw/e2e-seller-1280.png'});
// pembeli A melihat status baru lewat polling/reload
await A.p.reload();await A.p.waitForTimeout(900);await click(A.p,'[data-action="buyer-tab"][data-value="orders"]');
ok((await A.p.locator('body').innerText()).includes('Selesai'),'pembeli A melihat status Selesai');
// stok
await click(S.p,'[data-action="seller-tab"][data-value="menus"]');await S.p.waitForTimeout(500);
await click(S.p,'[data-action="stock"][data-id="menu-1"]');await S.p.waitForTimeout(900);
await B.p.reload();await B.p.waitForTimeout(900);
ok(await B.p.locator('[data-action="add"][data-id="menu-1"]:not([disabled])').count()===0,'menu-1 habis terlihat pembeli lain');
// reload penjual tetap login, lalu logout
await S.p.reload();await S.p.waitForTimeout(1000);
await click(S.p,'[data-action="mode"][data-value="seller"]');
ok(await S.p.locator('#authScreen[hidden]').count()===1,'sesi penjual bertahan setelah reload');
await click(S.p,'[data-action="logout"]');await S.p.waitForTimeout(600);
await click(S.p,'[data-action="mode"][data-value="seller"]');
ok(await S.p.locator('#authScreen:not([hidden])').count()===1,'setelah logout area penjual terkunci lagi');
for(const [n,x] of [['A',A],['B',B],['S',S]]) ok(x.p.errs.length===0,`tanpa error konsol ${n} ${x.p.errs.join('|')}`);
// mobile
const M=await mk(375);await M.p.goto(U);await M.p.waitForTimeout(900);
ok(await M.p.evaluate(()=>document.documentElement.scrollWidth-innerWidth)<=0,'375px tanpa overflow horizontal');
await M.p.screenshot({path:'/home/claude/sw/e2e-buyer-375.png'});
await b.close();})();
