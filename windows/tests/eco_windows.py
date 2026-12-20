"""Run an isolated viewer test on two logical processors with a private commit limit.
Use a fresh scratch directory. This does not emulate a physical 4 GiB computer.
"""
import ctypes as ct
from ctypes import wintypes as w
from pathlib import Path
import sys, os, json, subprocess, shutil

k = ct.WinDLL('kernel32', use_last_error=True)
sz = ct.c_size_t

class Basic(ct.Structure):
    _fields_ = [('process_time',ct.c_longlong), ('job_time',ct.c_longlong),
                ('flags',w.DWORD), ('minimum',sz), ('maximum',sz),
                ('active',w.DWORD), ('affinity',sz), ('priority',w.DWORD), ('scheduling',w.DWORD)]

class Limits(ct.Structure):
    _fields_ = [('basic',Basic), ('io',ct.c_ulonglong*6), ('process_memory',sz),
                ('job_memory',sz), ('process_peak',sz), ('job_peak',sz)]

def api(name, ret, *args):
    call=getattr(k,name)
    call.argtypes=args
    call.restype=ret
    return call

def check(value):
    if not value:
        raise ct.WinError(ct.get_last_error())
    return value

def main():
    exe,pdf,dest=map(lambda s:Path(s).resolve(),sys.argv[1:4])
    dest.mkdir(exist_ok=False)
    shutil.copyfile(pdf,dest/'Welcome.pdf')
    kind=sys.argv[4] if len(sys.argv)>4 else 'ui'
    assert kind in ['bench','ui']
    (dest/kind).touch()
    if len(sys.argv)>5:
        saved = dict(performance=int(sys.argv[5]),restore=False)
        if len(sys.argv)>6:
            # Simulate a later Settings change with the current install already applied.
            saved['setup_stamp']=json.loads(Path(sys.argv[6]).read_text())['setup_stamp']
        (dest/'settings.json').write_text(json.dumps(saved))
    env=dict(os.environ,LUMEN_RUST_DATA=str(dest),LUMEN_TEST_DIR=str(dest))
    H=w.HANDLE
    job=check(api('CreateJobObjectW',H,w.LPVOID,w.LPCWSTR)(None,None))
    limits=Limits()
    limits.basic.flags=0x10 | 0x100  # AFFINITY | PROCESS_MEMORY
    limits.basic.affinity=5  # processors 0 and 2 on the test PC
    limits.process_memory=256*1024*1024
    check(api('SetInformationJobObject',w.BOOL,H,ct.c_int,w.LPVOID,w.DWORD)(
        job,9,ct.byref(limits),ct.sizeof(limits)))
    # Limit just this short-lived harness and the viewer it starts.
    check(api('AssignProcessToJobObject',w.BOOL,H,H)(job,api('GetCurrentProcess',H)()))
    with subprocess.Popen([exe,dest/'Welcome.pdf'],cwd=dest,env=env) as p:
        handle=check(api('OpenProcess',H,w.DWORD,w.BOOL,w.DWORD)(0x1000,False,p.pid))
        mask,system=sz(),sz()
        check(api('GetProcessAffinityMask',w.BOOL,H,w.LPVOID,w.LPVOID)(handle,ct.byref(mask),ct.byref(system)))
        check(api('CloseHandle',w.BOOL,H)(handle))
        assert p.wait(timeout=35)==0
        assert mask.value == limits.basic.affinity, mask.value
    check(api('QueryInformationJobObject',w.BOOL,H,ct.c_int,w.LPVOID,w.DWORD,w.LPVOID)(
        job,9,ct.byref(limits),ct.sizeof(limits),None))
    info={'maxProcessCommitMiB':limits.process_memory//1048576,'viewerProcessorMask':mask.value,
          'peakSingleProcessCommitMiB':round(limits.process_peak/1048576,2),
          'renderer':(dest/'hardware.txt').read_text(encoding='utf8')}
    if kind=='ui':
        for key in ['complete','tiles.txt','print-check.txt','edit.txt','settings-hit']:
            info[key]=(dest/key).read_text().strip()
        assert info['complete']=='Undo clean true' and info['print-check.txt']=='print sheet true'
        assert info['edit.txt']=='dirty true before 186 after 186'
    else:
        samples=json.loads((dest/'scroll.json').read_text())
        positions=[i[1] for i in samples]
        assert positions[-1]==288 and positions==sorted(positions)
        info['scrollEnd']=positions[-1]
        info['performance']=(dest/'performance.txt').read_text()
    print(info)
    (dest/'limits.json').write_text(json.dumps(info,indent=2))

if __name__=='__main__':
    main()

