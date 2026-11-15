import sys
p=sys.argv[1]+'/crates/render/src/submit.rs'
s=open(p,encoding='utf-8',newline='').read()
old="let acquired = self.device.swapchain.acquire(&self.device.gpu);"
new='''#[cfg(feature = "profiling")]
        let diag = tracy_client::Client::running().map(|c| c.span_alloc(Some("diag acquire"), "render", file!(), line!(), 0));
        let acquired = self.device.swapchain.acquire(&self.device.gpu);
        #[cfg(feature = "profiling")]
        drop(diag);'''
assert s.count(old)==1
open(p,'w',encoding='utf-8',newline='').write(s.replace(old,new))
