// The same instrumentation DLL is used by all three command-line drivers.
// No motion integration, hit-testing, state transitions or application UI in here.
#define WIN32_LEAN_AND_MEAN
#define COBJMACROS
#include <windows.h>
#include <psapi.h>
#include <d3d11.h>
#include <d3dcompiler.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <math.h>
#define API __declspec(dllexport)
#define CHECK(e) do { HRESULT hr_=(e); if(FAILED(hr_)){fprintf(stderr,"%s failed 0x%08lx\n",#e,hr_);exit(3);} } while(0)
#define W 960
#define H 540
#define WARM 120
#define COUNT 720
typedef struct {
    double start, motion, submit, done, gpu;
    double x,y,z;
    unsigned pixel;
} Frame;
static Frame frames[WARM+COUNT];
static ID3D11Device *dev;
static ID3D11DeviceContext *ctx;
static ID3D11Texture2D *render, *sample;
static ID3D11Query *begin, *end, *disjoint;
static ID3D11Buffer *buf;
static HANDLE timer;
static double freq, baseline, cpu0;
static size_t ws0;
static DXGI_ADAPTER_DESC1 adapter;
static double now(void) { LARGE_INTEGER t;QueryPerformanceCounter(&t);return t.QuadPart*1000.0/freq; }
static double process_ms(void) {
    FILETIME c,e,k,u;
    if(!GetProcessTimes(GetCurrentProcess(),&c,&e,&k,&u))exit(4);
    return ((k.dwHighDateTime+(double)u.dwHighDateTime)*4294967296.+k.dwLowDateTime+u.dwLowDateTime)/10000.;
}
static PROCESS_MEMORY_COUNTERS_EX memory(void) {
    PROCESS_MEMORY_COUNTERS_EX m={.cb=sizeof(m)};
    if(!GetProcessMemoryInfo(GetCurrentProcess(),(PROCESS_MEMORY_COUNTERS*)&m,sizeof(m)))exit(5);
    return m;
}
static ID3DBlob *compile(const char *entry, const char *target) {
    ID3DBlob *blob=NULL,*msg=NULL;
    HRESULT hr=D3DCompileFromFile(L"tools/field-v01.hlsl",NULL,NULL,entry,target,D3DCOMPILE_OPTIMIZATION_LEVEL3,0,&blob,&msg);
    if(msg){fprintf(stderr,"%s\n",(char*)ID3D10Blob_GetBufferPointer(msg));ID3D10Blob_Release(msg);}
    CHECK(hr);
    return blob;
}
static ID3D11Query *query(D3D11_QUERY q) {
    ID3D11Query *r=NULL;
    D3D11_QUERY_DESC desc={q,0};
    CHECK(ID3D11Device_CreateQuery(dev,&desc,&r));
    return r;
}
API uint64_t field_init(void){
    LARGE_INTEGER q;QueryPerformanceFrequency(&q);freq=(double)q.QuadPart;
    timer=CreateWaitableTimerExW(NULL,NULL,CREATE_WAITABLE_TIMER_HIGH_RESOLUTION,TIMER_ALL_ACCESS);
    if(!timer)exit(6);
    IDXGIFactory1 *factory=NULL;
    CHECK(CreateDXGIFactory1(&IID_IDXGIFactory1,(void**)&factory));
    UINT vendor=GetEnvironmentVariableA("AETHER_INTEL",NULL,0)?0x8086:0x10de;
    for(UINT i=0;;++i) {
        IDXGIAdapter1 *ad=NULL;
        CHECK(IDXGIFactory1_EnumAdapters1(factory,i,&ad));
        CHECK(IDXGIAdapter1_GetDesc1(ad,&adapter));
        if(adapter.VendorId==vendor){
            CHECK(D3D11CreateDevice((IDXGIAdapter*)ad,D3D_DRIVER_TYPE_UNKNOWN,NULL,D3D11_CREATE_DEVICE_BGRA_SUPPORT,NULL,0,D3D11_SDK_VERSION,&dev,NULL,&ctx));
            IDXGIAdapter1_Release(ad);
            break;
        }
        IDXGIAdapter1_Release(ad);
    }
    IDXGIFactory1_Release(factory);
    D3D11_TEXTURE2D_DESC td={.Width=W,.Height=H,.MipLevels=1,.ArraySize=1,.Format=DXGI_FORMAT_B8G8R8A8_UNORM,.SampleDesc={1,0},.BindFlags=D3D11_BIND_RENDER_TARGET};
    CHECK(ID3D11Device_CreateTexture2D(dev,&td,NULL,&render));
    td.Width=td.Height=1;td.BindFlags=0;td.Usage=D3D11_USAGE_STAGING;td.CPUAccessFlags=D3D11_CPU_ACCESS_READ;
    CHECK(ID3D11Device_CreateTexture2D(dev,&td,NULL,&sample));
    ID3D11RenderTargetView *rt=NULL;
    CHECK(ID3D11Device_CreateRenderTargetView(dev,(ID3D11Resource*)render,NULL,&rt));
    ID3D11DeviceContext_OMSetRenderTargets(ctx,1,&rt,NULL);
    ID3D11RenderTargetView_Release(rt);
    D3D11_VIEWPORT vp={0,0,W,H,0,1};
    ID3D11DeviceContext_RSSetViewports(ctx,1,&vp);
    ID3DBlob *v=compile("vs","vs_5_0"), *p=compile("ps","ps_5_0");
    ID3D11VertexShader *vs=NULL;ID3D11PixelShader *ps=NULL;
    CHECK(ID3D11Device_CreateVertexShader(dev,ID3D10Blob_GetBufferPointer(v),ID3D10Blob_GetBufferSize(v),NULL,&vs));
    CHECK(ID3D11Device_CreatePixelShader(dev,ID3D10Blob_GetBufferPointer(p),ID3D10Blob_GetBufferSize(p),NULL,&ps));
    ID3D10Blob_Release(v);ID3D10Blob_Release(p);
    ID3D11DeviceContext_VSSetShader(ctx,vs,NULL,0);ID3D11DeviceContext_PSSetShader(ctx,ps,NULL,0);
    ID3D11VertexShader_Release(vs);ID3D11PixelShader_Release(ps);
    ID3D11DeviceContext_IASetPrimitiveTopology(ctx,D3D11_PRIMITIVE_TOPOLOGY_TRIANGLELIST);
    D3D11_BUFFER_DESC bd={.ByteWidth=64,.BindFlags=D3D11_BIND_CONSTANT_BUFFER};
    CHECK(ID3D11Device_CreateBuffer(dev,&bd,NULL,&buf));
    ID3D11DeviceContext_PSSetConstantBuffers(ctx,0,1,&buf);
    disjoint=query(D3D11_QUERY_TIMESTAMP_DISJOINT);begin=query(D3D11_QUERY_TIMESTAMP);end=query(D3D11_QUERY_TIMESTAMP);
    baseline=now();
    return COUNT+WARM;
}
API void field_input(uint64_t i){
    if(i>=COUNT+WARM)exit(7);
    double remaining=baseline+i*(1000./120.)-now();
    if(remaining>0.001){
        LARGE_INTEGER due={.QuadPart=-(LONGLONG)(remaining*10000.)};
        if(!SetWaitableTimer(timer,&due,0,NULL,NULL,FALSE)||WaitForSingleObject(timer,2000)!=WAIT_OBJECT_0)exit(8);
    }
    if(i==WARM){cpu0=process_ms();ws0=memory().WorkingSetSize;}
    frames[i].start=now();
    // Drop accumulated debt after an interruption instead of bursting many frames.
    if(frames[i].start-(baseline+i*(1000./120.))>8.3333)baseline=frames[i].start-i*(1000./120.);
}
static void read_query(ID3D11Query *q,void *p,UINT size){
    double until=now()+2000;
    for(;;){
        HRESULT hr=ID3D11DeviceContext_GetData(ctx,(ID3D11Asynchronous*)q,p,size,0);
        CHECK(hr);if(hr==S_OK)return;
        if(now()>until)exit(9);
        SwitchToThread();
    }
}
API void field_draw(uint64_t i,double x,double y,double z){
    if(i>=COUNT+WARM || !isfinite(x+y+z))exit(10);
    Frame *f=&frames[i]; f->motion=now();f->x=x;f->y=y;f->z=z;
    float data[16]={W,H,(float)i/120.f,(float)z,.12f+.76f*(float)x,.25f+.5f*(float)y,0,0,.64f,.59f,.68f,.52f,.52f,0,1,0};
    ID3D11DeviceContext_UpdateSubresource(ctx,(ID3D11Resource*)buf,0,NULL,data,0,0);
    ID3D11DeviceContext_Begin(ctx,(ID3D11Asynchronous*)disjoint);
    ID3D11DeviceContext_End(ctx,(ID3D11Asynchronous*)begin);
    ID3D11DeviceContext_Draw(ctx,3,0);
    ID3D11DeviceContext_End(ctx,(ID3D11Asynchronous*)end);
    ID3D11DeviceContext_End(ctx,(ID3D11Asynchronous*)disjoint);
    f->submit=now();
    D3D11_BOX pixel={W/2,H/2,0,W/2+1,H/2+1,1};
    ID3D11DeviceContext_CopySubresourceRegion(ctx,(ID3D11Resource*)sample,0,0,0,0,(ID3D11Resource*)render,0,&pixel);
    D3D11_MAPPED_SUBRESOURCE mapped;
    CHECK(ID3D11DeviceContext_Map(ctx,(ID3D11Resource*)sample,0,D3D11_MAP_READ,0,&mapped));
    f->pixel=*(unsigned*)mapped.pData;
    ID3D11DeviceContext_Unmap(ctx,(ID3D11Resource*)sample,0);
    f->done=now();
    D3D11_QUERY_DATA_TIMESTAMP_DISJOINT d={0};
    UINT64 a=0,b=0;
    read_query(disjoint,&d,sizeof d);read_query(begin,&a,sizeof a);read_query(end,&b,sizeof b);
    f->gpu=(!d.Disjoint && d.Frequency && b>=a)?(b-a)*1000./d.Frequency:-1.;
}
API void field_finish(void){
    double elapsed=now()-frames[WARM].start, cpu=process_ms()-cpu0;
    PROCESS_MEMORY_COUNTERS_EX m=memory();
    printf("vendor,device,elapsed_ms,cpu_ms,ws_start,ws_end,ws_peak,private_end\n");
    printf("%04x,%04x,%.6f,%.6f,%zu,%zu,%zu,%zu\n",adapter.VendorId,adapter.DeviceId,elapsed,cpu,ws0,m.WorkingSetSize,m.PeakWorkingSetSize,m.PrivateUsage);
    puts("frame,interval_ms,step_us,encode_ms,readback_ms,gpu_ms,x,y,split,pixel");
    for(int j=WARM;j<WARM+COUNT;j++){
        Frame f=frames[j];
        printf("%d,%.6f,%.3f,%.6f,%.6f,%.6f,%.14g,%.14g,%.14g,%08x\n",j,f.start-frames[j-1].start,(f.motion-f.start)*1000.,f.submit-f.start,f.done-f.start,f.gpu,f.x,f.y,f.z,f.pixel);
    }
    ID3D11DeviceContext_ClearState(ctx);ID3D11DeviceContext_Flush(ctx);
    ID3D11Query_Release(begin);ID3D11Query_Release(end);ID3D11Query_Release(disjoint);
    ID3D11Buffer_Release(buf);ID3D11Texture2D_Release(sample);ID3D11Texture2D_Release(render);
    ID3D11DeviceContext_Release(ctx);ID3D11Device_Release(dev);CloseHandle(timer);
}

