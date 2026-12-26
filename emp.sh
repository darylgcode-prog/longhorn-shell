set -e; cd /home/claude/longhorn; X=target/x86_64-pc-windows-gnu/release/longhorn.exe
echo "volcado: $(strings $X | grep -cE 'volcado|trans.txt|frases.txt|tsuno_orden|tsuno_pos' || true)"; cp $X ../out/
python3 - <<'P'
import zipfile,glob
z=zipfile.ZipFile('/home/claude/out/longhorn-codigo.zip','w',zipfile.ZIP_DEFLATED)
for f in ['Cargo.toml','Cargo.lock','build.rs','longhorn.rc','longhorn.manifest','longhorn.ico','LEEME.md','CREDITOS.md']+glob.glob('src/**/*.rs',recursive=True)+glob.glob('arte/*.*')+glob.glob('arte/xp/*.*'): z.write(f,'longhorn/'+f)
z.close()
P
ls -l ../out
