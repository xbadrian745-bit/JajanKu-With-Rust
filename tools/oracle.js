const {chromium}=require('/home/claude/build/node_modules/playwright');
const fs=require('fs');
(async()=>{
const b=await chromium.launch({executablePath:'/usr/bin/google-chrome',args:['--no-sandbox']});
const ctx=await b.newContext({viewport:{width:1280,height:900}});
const p=await ctx.newPage();const errs=[];p.on('pageerror',e=>errs.push(e.message));
await p.route(/^https?:/,r=>r.abort());
await p.addInitScript(()=>{ if(!sessionStorage.getItem('x')){sessionStorage.setItem('x','1');sessionStorage.setItem('jajanku_seller_session_v1','1');} });
await p.goto('file:///home/claude/sw/t.html');await p.waitForTimeout(700);
const wait=()=>p.waitForTimeout(250);
const click=async sel=>{await p.locator(sel).first().click({force:true});await wait();};
const confirmYes=()=>click('#confirmYes');
const scenarios=[];
const checkout=async(sc)=>{
  await p.evaluate(sc=>{
    localStorage.setItem('canteengo_cart_v1',JSON.stringify(sc.cart.map(c=>({menuId:c.menuId,name:c.name,price:c.price,image:'',qty:c.qty,note:c.note}))));
    localStorage.setItem('canteengo_buyer_info_v1',JSON.stringify({name:sc.buyerName,pickupTime:sc.pickupTime,paymentMethod:sc.paymentMethod}));
  },sc);
  await p.reload();await p.waitForTimeout(600);
  await click('[data-action="open-cart"]');await click('[data-action="checkout"]');
  if(sc.paymentMethod==='QRIS'){await click('[data-action="pay"]');}
  await p.waitForTimeout(300);
  await p.evaluate(()=>document.querySelectorAll('dialog[open]').forEach(d=>d.close()));
};
const S=[
 {cart:[{menuId:'menu-1',name:'Nasi Goreng Spesial',price:15000,qty:2,note:' pedas '},{menuId:'menu-5',name:'Es Teh Manis',price:4000,qty:1,note:''}],buyerName:'  Siti  ',pickupTime:'Jam Istirahat 2 (12:00)',paymentMethod:'Tunai'},
 {cart:[{menuId:'menu-3',name:'Mie Ayam Bakso',price:14000,qty:1,note:''}],buyerName:'Budi',pickupTime:'Ambil Sekarang',paymentMethod:'QRIS'},
 {cart:[{menuId:'menu-5',name:'Es Teh Manis',price:4000,qty:3,note:'tanpa gula'}],buyerName:'Ani',pickupTime:'Jam Istirahat 1 (09:30)',paymentMethod:'QRIS'},
];
for(const sc of S) await checkout(sc);
const seller=async tab=>{await click('[data-action="mode"][data-value="seller"]');await click(`[data-action="seller-tab"][data-value="${tab}"]`);};
const buyer=async tab=>{await click('[data-action="mode"][data-value="buyer"]');await click(`[data-action="buyer-tab"][data-value="${tab}"]`);};
// CGO-3 dibatalkan pembeli
await buyer('orders');await click('[data-action="buyer-cancel"][data-id="CGO-3"]');await confirmYes();
// CGO-1 selesai oleh penjual
await seller('orders');
for(const st of ['Sedang Disiapkan','Siap Diambil','Selesai']){await click(`[data-action="status"][data-id="CGO-1"][data-value="${st}"]`);}
// CGO-2 dibatalkan penjual lalu refund
await p.evaluate(()=>{});
await click('[data-action="order-filter"][data-value="Semua"]');
await click('[data-action="cancel-order"][data-id="CGO-2"]');await confirmYes();
await click('[data-action="refund-done"][data-id="CGO-2"]');await confirmYes();
// ulasan CGO-1 item 0
await buyer('orders');
await click('[data-action="star"][data-id="CGO-1_0"][data-value="4"]');
await p.fill('[data-input="comment"][data-id="CGO-1_0"]',' mantap ');
await click('[data-action="send-review"][data-id="CGO-1"][data-value="0"]');
await seller('report');
const stats=await p.locator('#stats').innerText();
const orders=await p.evaluate(()=>JSON.parse(localStorage.getItem('canteengo_orders_v1')));
const menus=await p.evaluate(()=>JSON.parse(localStorage.getItem('canteengo_menus_v1')));
const seq=await p.evaluate(()=>localStorage.getItem('canteengo_order_seq_v1'));
fs.writeFileSync('/home/claude/jajanku-rs/crates/domain/tests/golden.json',JSON.stringify({scenarios:S,orders,menus,stats,seq},null,1));
console.log('orders',orders.map(o=>[o.id,o.status,o.paymentStatus,o.cancelledBy,o.total].join('|')));
console.log('reviews',menus.flatMap(m=>m.reviews.map(r=>m.id+':'+JSON.stringify(r))));
console.log('stats',stats.replace(/\n+/g,' / '));console.log('errs',errs.join()||'none','seq',seq);
await b.close();})();
