package com.lumenpdf.reader;

import android.app.*;
import android.os.*;
import android.view.*;
import android.view.animation.*;
import android.widget.*;
import android.content.*;
import android.content.res.Configuration;
import android.provider.OpenableColumns;
import android.provider.DocumentsContract;
import android.print.PrintManager;
import android.graphics.*;
import android.graphics.drawable.*;
import android.net.Uri;
import android.database.Cursor;
import android.text.*;
import android.animation.ValueAnimator;
import com.tom_roush.pdfbox.android.PDFBoxResourceLoader;
import java.io.*;
import java.util.*;
import java.util.concurrent.*;
import org.json.*;

public class MainActivity extends Activity {
    static final int OPEN=7,SAVE=8,IMAGE=9,RENAME_COPY=10;
    static final int MATCH=-1,WRAP=-2;
    static final int[] COLORS={0xffffcf38,0xff55cf91,0xffff82b1,0xffa78aff,0xff64bafb};
    static final int[] INKS={0xffdb8300,0xff137556,0xffd32261,0xff6633cf,0xff1968d4};
    static final String[] MODES={"Auto","Full","Lite","Eco"};
    final ExecutorService io=Executors.newSingleThreadExecutor(),pdf=Executors.newSingleThreadExecutor();
    final Map<Integer,Integer> requested=new HashMap<>(),quality=new HashMap<>();
    final Set<Integer> failed=new HashSet<>();
    final ArrayList<String> recent=new ArrayList<>();
    final Map<String,Integer> outline=new LinkedHashMap<>();
    final Handler handler=new Handler(Looper.getMainLooper());
    SharedPreferences pref;
    FrameLayout root,center;
    LinearLayout sidebar,notes;
    PageCanvas pages;
    TextView counter;
    ImageButton star;
    Glass tools,palette,handle;
    Book book;
    Dialog sheet;
    boolean left,light,pinned,sorted,inFocus,showSide,showNotes,showOutline,loading,checking,selectionPulse;
    boolean quiet;
    int mode,tool,lastTool=1,color,serial=0;
    int bg,panel,fg,muted,accent,tint,onAccent,canvasColor;
    float density,guiScale=1;
    void updateScale(){
        Configuration cfg=getResources().getConfiguration();
        guiScale=cfg.screenWidthDp>cfg.screenHeightDp?.75f:1f;
        density=getResources().getDisplayMetrics().density*guiScale;
    }
    int pageDp(float n){return Math.round(n*getResources().getDisplayMetrics().density);}
    int dp(float d){return Math.round(d*density);}
    int available(){return (getResources().getConfiguration().screenWidthDp);}
    boolean horizontalPhone(){
        Configuration c=getResources().getConfiguration();
        return c.screenWidthDp>c.screenHeightDp&&c.screenHeightDp<540;
    }
    int topInset(){return inFocus?0:dp(horizontalPhone()?60:72);}
    boolean wide(){return available()>=720&&!horizontalPhone();}
    boolean expanded(){return wide()&&available()>=950;}
    boolean reduced(){return quiet||mode==3||!ValueAnimator.areAnimatorsEnabled();}
    boolean full(){
        if(mode!=0)return mode==1;
        ActivityManager am=(ActivityManager)getSystemService(ACTIVITY_SERVICE);
        return !am.isLowRamDevice()&&am.getMemoryClass()>=192&&Runtime.getRuntime().availableProcessors()>=4;
    }
    int budget(){return Math.min(((ActivityManager)getSystemService(ACTIVITY_SERVICE)).getMemoryClass()/4,mode==3?10:full()?48:22)*1024*1024;}
    final Editor editor=new Editor(this);
    int custom,penSize,eraser;
    int nib;
    final AnnotationMenus annotationMenus=new AnnotationMenus(this);
    int shade(int index){return index==5?custom:(tool==Mark.PEN||tool==Mark.TEXT||tool==Mark.ADD_TEXT?INKS:COLORS)[index];}
    int inkColor(){return shade(color);}
    void chooseColour(int index){
        color=index;pref.edit().putInt("custom",custom).putInt("colour",color).apply();
        if(tool==Mark.ERASE||tool==Mark.IMAGE||tool==4)tool=lastTool=Mark.PEN;
        updateTools(false);
    }
    void theme(){
        bg=light?0xfff6f5fc:0xff14141c;panel=light?0xffffffff:0xff23232f;
        fg=light?0xff241d39:0xfff6f3ff;muted=light?0xff625d72:0xffb7b3ca;
        accent=light?0xff6846b8:0xffcabaff;onAccent=light?Color.WHITE:0xff2a1d47;
        tint=light?0xffe9e0ff:0xff3b3157;canvasColor=light?0xffdedce9:0xff0f0f16;
        getWindow().setStatusBarColor(bg);getWindow().setNavigationBarColor(bg);
        getWindow().getDecorView().setSystemUiVisibility(light?View.SYSTEM_UI_FLAG_LIGHT_STATUS_BAR|View.SYSTEM_UI_FLAG_LIGHT_NAVIGATION_BAR:0);
        root.setBackgroundColor(bg);
    }
    @Override public void onCreate(Bundle saved){
        super.onCreate(saved);
        updateScale();
        PDFBoxResourceLoader.init(getApplicationContext());
        pref=getSharedPreferences("library",0);light=pref.getBoolean("light",false);
        mode=pref.getInt("mode",0);left=pref.getBoolean("left",false);quiet=pref.getBoolean("quiet",false);
        nib=Math.max(0,Math.min(7,pref.getInt("nib",0)));color=pref.getInt("colour",0);custom=pref.getInt("custom",0xff7d49ea);penSize=pref.getInt("width",3);eraser=pref.getInt("eraser",22);
        root=new FrameLayout(this);theme();
        root.setOnApplyWindowInsetsListener((v,i)->{
            v.setPadding(i.getSystemWindowInsetLeft(),i.getSystemWindowInsetTop(),i.getSystemWindowInsetRight(),i.getSystemWindowInsetBottom());
            return i;
        });
        if(Build.VERSION.SDK_INT>=30)getWindow().setDecorFitsSystemWindows(false);
        setContentView(root);
        try{JSONArray arr=new JSONArray(pref.getString("items","[]"));for(int i=0;i<arr.length();i++)recent.add(arr.getString(i));}catch(Exception ignored){}
        if(!pref.contains("items"))recent.add(Book.SAMPLE);
        if(saved!=null){renameSource=saved.getString("rename");editor.restore(saved);}
        String src=saved==null?null:saved.getString("src");
        if(saved==null&&Intent.ACTION_VIEW.equals(getIntent().getAction())&&getIntent().getData()!=null)src=getIntent().getDataString();
        if(src!=null&&(Book.SAMPLE.equals(src)||"content".equals(Uri.parse(src).getScheme())))open(src);
        else library();
    }
    @Override protected void onSaveInstanceState(Bundle b){super.onSaveInstanceState(b);if(book!=null)b.putString("src",book.uri);editor.persist(b);b.putString("rename",renameSource);}
    @Override public void onConfigurationChanged(Configuration c){
        super.onConfigurationChanged(c);
        Dialog draft=sheet==editor.draft&&sheet!=null&&sheet.isShowing()?sheet:null;
        if(draft!=null)sheet=null;
        dismiss();
        updateScale();
        if(book!=null){showSide=wide();showNotes=expanded();reader();}
        else if(!loading)library();
        if(draft!=null){
            sheet=draft;Window win=sheet.getWindow();
            win.setGravity(wide()||horizontalPhone()?Gravity.CENTER:Gravity.BOTTOM);
            win.setLayout(wide()||horizontalPhone()?dp(Math.min(470,available()-20)):MATCH,WRAP);
        }
    }
    @Override protected void onPause(){super.onPause();remember();}
    @Override protected void onDestroy(){
        dismiss();release();handler.removeCallbacksAndMessages(null);io.shutdown();pdf.shutdown();super.onDestroy();
    }
    void remember(){
        if(book==null)return;book.position();
        pref.edit().putInt("at:"+book.uri,book.page).putInt("n:"+book.uri,book.count).apply();
    }
    void release(){
        deferred=null;annotationMenus.close();editor.reset();serial++;remember();if(pages!=null)pages.stopMotion();Book b=book;book=null;pages=null;loading=false;tools=null;palette=null;handle=null;sidebar=null;notes=null;center=null;
        if(b!=null){
            b.closed=true;
            // Let both queues finish any outstanding export and render work
            // before releasing the private source copy.
            java.util.concurrent.CountDownLatch done=new java.util.concurrent.CountDownLatch(1);
            pdf.execute(done::countDown);
            io.execute(()->{try{done.await();}catch(InterruptedException ex){Thread.currentThread().interrupt();}b.close();});
        }
        requested.clear();failed.clear();quality.clear();outline.clear();
    }
    void toast(String s){Toast.makeText(this,s,Toast.LENGTH_SHORT).show();}
    void dismiss(){if(sheet!=null){sheet.dismiss();sheet=null;}}
    LinearLayout row(){LinearLayout l=new LinearLayout(this);l.setOrientation(LinearLayout.HORIZONTAL);l.setGravity(Gravity.CENTER_VERTICAL);return l;}
    LinearLayout column(){LinearLayout l=new LinearLayout(this);l.setOrientation(LinearLayout.VERTICAL);return l;}
    void fill(LinearLayout l,View v){l.addView(v,l.getOrientation()==LinearLayout.VERTICAL?new LinearLayout.LayoutParams(MATCH,0,1):new LinearLayout.LayoutParams(0,WRAP,1));}
    void gap(LinearLayout l,int h){l.addView(new Space(this),dp(h),dp(h));}
    GradientDrawable shape(int color,int radius){
        GradientDrawable g=new GradientDrawable();g.setColor(color);g.setCornerRadius(dp(radius));return g;
    }
    TextView text(String s,float size,int color,boolean strong){
        TextView t=new ClearInk.Label(this);t.setText(s);t.setTextColor(color);t.setTextSize(size*guiScale);t.setGravity(Gravity.CENTER_VERTICAL);
        if(strong)t.setTypeface(Typeface.create("sans-serif-medium",0));
        return t;
    }
    void bind(View v,String description,Runnable run){
        if(description!=null)v.setContentDescription(description);
        v.setFocusable(true);v.setClickable(true);
        v.setOnClickListener(x->run.run());
        v.setForeground(new RippleDrawable(android.content.res.ColorStateList.valueOf(0x447c63cb),null,shape(Color.WHITE,24)));
    }
    ImageButton icon(int res,String hint,Runnable run){
        ImageButton b=new ClearInk.Icon(this);b.setImageResource(res);b.setColorFilter(fg);b.setBackground(null);
        b.setScaleType(guiScale<1?ImageView.ScaleType.FIT_CENTER:ImageView.ScaleType.CENTER_INSIDE);b.setPadding(dp(10),dp(10),dp(10),dp(10));bind(b,hint,run);
        return b;
    }
    ImageButton button(LinearLayout l,int res,String hint,Runnable run){
        ImageButton b=icon(res,hint,run);l.addView(b,dp(46),dp(48));return b;
    }
    TextView chip(String name,boolean primary,Runnable run){
        TextView b=text(name,14,primary?onAccent:accent,true);b.setGravity(Gravity.CENTER);b.setBackground(shape(primary?accent:tint,32));
        b.setPadding(dp(16),0,dp(16),0);b.setMinHeight(dp(44));bind(b,null,run);return b;
    }
    void add(FrameLayout f,View v,int w,int h,int gravity,int x,int y){
        FrameLayout.LayoutParams p=new FrameLayout.LayoutParams(w,h,gravity);
        if((gravity&Gravity.HORIZONTAL_GRAVITY_MASK)==Gravity.RIGHT)p.rightMargin=x;else p.leftMargin=x;
        if((gravity&Gravity.VERTICAL_GRAVITY_MASK)==Gravity.BOTTOM)p.bottomMargin=y;else p.topMargin=y;
        f.addView(v,p);
    }
    File cover(String uri){
        return new File(getCacheDir(),"thumb-"+pref.getString("cover:"+uri,"missing")+".jpg");
    }
    void loadCover(ImageView view,String uri){
        File thumb=cover(uri);
        if(!thumb.isFile())return;
        io.execute(()->{
            Bitmap b=BitmapFactory.decodeFile(thumb.getPath());
            if(b!=null)runOnUiThread(()->{
                if(view.isAttachedToWindow()||book==null){
                    view.setPadding(0,0,0,0);view.clearColorFilter();view.setImageBitmap(b);
                }
            });
        });
    }
    void cacheCover(Book b){
        if(b.uri.equals(Book.SAMPLE))return;
        io.execute(()->{
            File dest=new File(getCacheDir(),"thumb-"+b.id+".jpg");
            if(b.closed||dest.isFile())return;
            Bitmap bm=b.render(0,300);
            if(bm==null)return;
            try(FileOutputStream out=new FileOutputStream(dest)){bm.compress(Bitmap.CompressFormat.JPEG,85,out);}
            catch(IOException ignore){dest.delete();}
        });
    }
    String title(String u){return u.equals(Book.SAMPLE)?"Alpine Atlas.pdf":pref.getString("name:"+u,"Document.pdf");}
    String name(String u){
        if(Book.SAMPLE.equals(u))return "Alpine Atlas.pdf";
        try(Cursor cur=getContentResolver().query(Uri.parse(u),new String[]{OpenableColumns.DISPLAY_NAME},null,null,null)){
            if(cur!=null&&cur.moveToFirst()&&!cur.isNull(0))return cur.getString(0).replace('\n',' ');
        }catch(Exception ignored){}
        return "Document.pdf";
    }
    void saveItems(){pref.edit().putString("items",new JSONArray(recent).toString()).apply();}
    void pick(){
        Intent intent=new Intent(Intent.ACTION_OPEN_DOCUMENT).addCategory(Intent.CATEGORY_OPENABLE).setType("application/pdf");
        intent.addFlags(Intent.FLAG_GRANT_READ_URI_PERMISSION|Intent.FLAG_GRANT_WRITE_URI_PERMISSION|Intent.FLAG_GRANT_PERSISTABLE_URI_PERMISSION);
        try{startActivityForResult(intent,OPEN);}catch(Exception e){toast("No document picker available");}
    }
    @Override protected void onActivityResult(int req,int result,Intent data){
        super.onActivityResult(req,result,data);
        if(result!=RESULT_OK||data==null||data.getData()==null){
            if(req==IMAGE)editor.pending=null;
            if(req==RENAME_COPY)renameSource=null;
            return;
        }
        Uri u=data.getData();
        if(req==OPEN){
            try{getContentResolver().takePersistableUriPermission(u,data.getFlags()&3);}catch(Exception ignored){}
            open(u.toString());
        }else if(req==SAVE||req==IMAGE){
            if(book==null&&loading){deferred=u;deferredRequest=req;}
            else if(book!=null){if(req==SAVE)saveCopy(u);else editor.imagePicked(u);}
        }
        else if(req==RENAME_COPY&&renameSource!=null){
            try{getContentResolver().takePersistableUriPermission(u,data.getFlags()&3);}catch(Exception ignored){}
            deliver(renameSource,false,u);renameSource=null;
        }
    }
    Uri deferred;int deferredRequest;
    void open(String src){
        dismiss();release();int token=serial;loading=true;root.removeAllViews();
        LinearLayout box=column();box.setGravity(Gravity.CENTER);box.addView(new ProgressBar(this));gap(box,16);box.addView(text("Opening PDF…",16,fg,true));root.addView(box);
        io.execute(()->{
            try{
                String title=name(src);
                Book b=new Book(getApplicationContext(),src,title,budget());
                runOnUiThread(()->{
                    if(serial!=token||isDestroyed()){b.close();return;}
                    book=b;loading=false;checking=true;
                    pref.edit().putString("name:"+src,title).putString("cover:"+src,b.id).apply();recent.remove(src);recent.add(0,src);
                    if(recent.size()>50)recent.remove(recent.size()-1);saveItems();
                    showSide=wide();showNotes=expanded();showOutline=false;tool=expanded()?4:0;inFocus=false;
                    reader();remember();cacheCover(b);
                    pdf.execute(()->{
                        Map<String,Integer> tmp=new LinkedHashMap<>();
                        ArrayList<Mark> imported=new ArrayList<>();
                        try{tmp.putAll(b.outline(imported));}catch(Exception|OutOfMemoryError|LinkageError e){b.readOnly=true;}
                        runOnUiThread(()->{if(book==b){checking=false;outline.putAll(tmp);b.embedded.addAll(imported);if(!imported.isEmpty()){pages.refresh();updateNotes();}if(b.readOnly){tool=0;updateTools(false);toast("Read-only document");}if(showOutline)updateSide();
                            if(deferred!=null){
                                Uri uri=deferred;deferred=null;
                                if(deferredRequest==SAVE)saveCopy(uri);else editor.imagePicked(uri);
                            }
                        }});
                    });
                });
            }catch(Exception|OutOfMemoryError|LinkageError ex){runOnUiThread(()->{
                if(serial!=token||isDestroyed())return;
                loading=false;library();toast("Could not open PDF. Check access or password protection.");
            });}
        });
    }
    void library(){
        dismiss();release();root.removeAllViews();theme();
        FrameLayout body=new FrameLayout(this);int m=dp(wide()?46:20);
        LinearLayout bar=row();ImageView logo=new ImageView(this);logo.setImageResource(R.drawable.lumen);
        bar.addView(logo,dp(32),dp(32));gap(bar,10);fill(bar,text("LUMEN PDF",17,fg,true));
        button(bar,R.drawable.ic_search,"Find document",()->find(true));button(bar,R.drawable.ic_gear,"Settings",this::settings);
        ScrollView sc=new ScrollView(this);sc.setVerticalScrollBarEnabled(false);body.addView(sc,MATCH,MATCH);
        Glass cap=new Glass(this,null,false);cap.header=true;cap.library=sc;
        bar.setPadding(dp(14),0,dp(5),0);cap.addView(bar,MATCH,MATCH);
        placeHeader(body,cap);
        sc.setOnScrollChangeListener((v,x,y,ox,oy)->{cap.dirty=true;cap.invalidate();});
        LinearLayout list=column();list.setPadding(m,dp(horizontalPhone()?65:80),m,dp(110));sc.addView(list);
        list.addView(text("Library",36,fg,true));gap(list,17);
        if(!recent.isEmpty()){
        String first=recent.get(0);
        FrameLayout card=new FrameLayout(this);card.setBackground(shape(panel,26));card.setClipToOutline(true);
        ImageView art=new ImageView(this);art.setScaleType(ImageView.ScaleType.CENTER_CROP);if(first.equals(Book.SAMPLE))art.setImageResource(R.drawable.alpine);
        else{art.setBackgroundColor(0xff393055);loadCover(art,first);}
        card.addView(art,MATCH,MATCH);
        card.setForeground(new GradientDrawable(GradientDrawable.Orientation.TOP_BOTTOM,new int[]{0x490c0521,0x480b0328,0xec110c28}));
        View cover=new View(this);cover.setBackground(card.getForeground());card.setForeground(null);card.addView(cover,MATCH,MATCH);
        LinearLayout copy=column();copy.setPadding(dp(20),dp(18),dp(20),dp(19));
        TextView badge=text("CONTINUE READING",11,Color.WHITE,true);badge.setLetterSpacing(.1f);badge.setPadding(dp(12),dp(6),dp(12),dp(6));badge.setBackground(shape(0x690d0922,20));copy.addView(badge,WRAP,WRAP);
        fill(copy,new Space(this));
        TextView label=text(title(first).replaceFirst("(?i)\\.pdf$",""),28,Color.WHITE,true);
        label.setSingleLine();label.setEllipsize(TextUtils.TruncateAt.END);label.setPadding(0,0,dp(57),0);copy.addView(label);
        int n=pref.getInt("n:"+first,8),p=pref.getInt("at:"+first,2)+1;
        copy.addView(text("Page "+p+" of "+n+"   ·   "+Math.round(100f*p/n)+"% read",14,Color.WHITE,false));gap(copy,12);
        LinearLayout track=row();track.setBackground(shape(0x55ffffff,4));View prog=new View(this);prog.setBackground(shape(0xffe3d6ff,4));
        track.setWeightSum(n);track.addView(prog,new LinearLayout.LayoutParams(0,MATCH,p));copy.addView(track,dp(170),dp(4));card.addView(copy,MATCH,MATCH);
        ImageView arrow=new ImageView(this);arrow.setImageResource(R.drawable.ic_next);arrow.setScaleType(ImageView.ScaleType.CENTER_INSIDE);
        GradientDrawable ring=shape(0x32ffffff,30);ring.setStroke(dp(1),0x66ffffff);arrow.setBackground(ring);
        add(card,arrow,dp(48),dp(48),Gravity.RIGHT|Gravity.BOTTOM,dp(19),dp(19));
        bind(card,"Continue reading "+title(first),()->open(first));list.addView(card,MATCH,dp(horizontalPhone()?145:wide()?236:208));
        }else{
            list.addView(text("Open a PDF to start your library.",16,muted,false));gap(list,14);
            list.addView(chip("Open sample document",false,()->open(Book.SAMPLE)));
        }
        gap(list,16);LinearLayout tabs=row();tabs.addView(chip("Recent",!pinned,()->{pinned=false;library();}));gap(tabs,8);tabs.addView(chip("Pinned",pinned,()->{pinned=true;library();}));fill(tabs,new Space(this));
        button(tabs,R.drawable.ic_sort,"Change sort order",()->{sorted=!sorted;library();toast(sorted?"Sorted by name":"Most recent first");});list.addView(tabs);
        ArrayList<String> names=new ArrayList<>(recent);
        if(sorted)names.sort(Comparator.comparing(this::title));
        int shown=0;
        for(String u:names){
            boolean pin=pref.getBoolean("pin:"+u,false);if(pinned&&!pin)continue;shown++;
            LinearLayout item=row();ImageView thumb=new ImageView(this);thumb.setScaleType(ImageView.ScaleType.CENTER_CROP);
            if(u.equals(Book.SAMPLE))thumb.setImageResource(R.drawable.alpine);else{thumb.setImageResource(R.drawable.ic_file);thumb.setBackground(shape(tint,7));thumb.setColorFilter(accent);thumb.setPadding(dp(10),dp(12),dp(10),dp(12));}
            if(!u.equals(Book.SAMPLE))loadCover(thumb,u);
            thumb.setBackground(shape(tint,6));thumb.setClipToOutline(true);
            item.addView(thumb,dp(46),dp(60));gap(item,14);
            LinearLayout info=column();TextView t=text(title(u),16,fg,true);t.setSingleLine();t.setEllipsize(TextUtils.TruncateAt.MIDDLE);info.addView(t);gap(info,4);
            info.addView(text((u.equals(Book.SAMPLE)?"Sample PDF":"PDF")+"   ·   "+pref.getInt("n:"+u,8)+" pages",13,muted,false));
            fill(item,info);button(item,R.drawable.ic_more,"Options for "+title(u),()->fileMenu(u));
            bind(item,"Open "+title(u),()->open(u));list.addView(item,MATCH,dp(84));
        }
        if(shown==0&&pinned){gap(list,22);list.addView(text("Use a document’s menu to pin it here.",15,muted,false));}
        root.addView(body,MATCH,MATCH);
        TextView fab=chip("＋   Open PDF",true,this::pick);fab.setTextSize(16*guiScale);fab.setElevation(dp(6));
        add(root,fab,dp(148),dp(56),Gravity.RIGHT|Gravity.BOTTOM,m,dp(22));
        reveal(body);
    }
    void fileMenu(String u){
        LinearLayout l=sheet(title(u));boolean pin=pref.getBoolean("pin:"+u,false);
        action(l,R.drawable.ic_file,"Open PDF",()->open(u));
        action(l,R.drawable.ic_pin,pin?"Unpin":"Pin to library",()->{pref.edit().putBoolean("pin:"+u,!pin).apply();library();});
        action(l,R.drawable.ic_share,"Share PDF",()->deliver(u,false,null));
        action(l,R.drawable.ic_print,"Print",()->deliver(u,true,null));
        action(l,R.drawable.ic_pen,"Rename PDF",()->rename(u));
        action(l,R.drawable.ic_trash,"Remove from home",()->{
            LinearLayout box=sheet("Remove from home?");
            box.addView(text(title(u)+" will disappear from Recent and Pinned. Your file and local edits will stay on this device.",15,muted,false));
            gap(box,18);
            box.addView(chip("Remove from home",true,()->{
                recent.remove(u);saveItems();cover(u).delete();
                SharedPreferences.Editor p=pref.edit();
                for(String key:new String[]{"cover:","pin:","name:","at:","n:"})p.remove(key+u);
                p.apply();
                for(UriPermission permission:getContentResolver().getPersistedUriPermissions()){
                    if(permission.getUri().toString().equals(u))try{
                        getContentResolver().releasePersistableUriPermission(permission.getUri(),(permission.isReadPermission()?1:0)|(permission.isWritePermission()?2:0));
                    }catch(Exception ignored){}
                }
                library();
            }));
        });
    }
    String renameSource;
    void rename(String u){
        LinearLayout box=sheet("Rename PDF");
        EditText t=input(box,"File name");t.setSingleLine(true);t.setText(title(u).replaceFirst("(?i)\\.pdf$",""));t.selectAll();
        box.addView(text("The .pdf extension is added automatically. If this location is read-only, you can save a renamed copy.",14,muted,false));
        gap(box,16);
        box.addView(chip(Book.SAMPLE.equals(u)?"Save renamed copy":"Rename",true,()->{
            String base=t.getText().toString().trim().replaceFirst("(?i)\\.pdf$","").trim();
            if(base.isEmpty()||base.equals(".")||base.equals("..")||base.length()>160||base.matches(".*[\\\\/:*?\"<>|\\p{Cntrl}].*")){t.setError("Choose a valid file name");return;}
            String name=base+".pdf";dismiss();
            if(name.equals(title(u)))return;
            if(Book.SAMPLE.equals(u)){renamedCopy(u,name);return;}
            io.execute(()->{
                try{
                    Uri original=Uri.parse(u);
                    if(!DocumentsContract.isDocumentUri(this,original))throw new IOException();
                    Uri next=DocumentsContract.renameDocument(getContentResolver(),original,name);
                    if(next==null)throw new IOException();
                    try{getContentResolver().takePersistableUriPermission(next,3);}catch(Exception ignored){}
                    String actual=name(next.toString()),v=next.toString();
                    runOnUiThread(()->{
                        if(isDestroyed())return;
                        int index=recent.indexOf(u);
                        if(index>=0){recent.set(index,v);saveItems();}
                        SharedPreferences.Editor p=pref.edit();
                        p.putString("name:"+v,actual).putInt("n:"+v,pref.getInt("n:"+u,1)).putInt("at:"+v,pref.getInt("at:"+u,0))
                            .putBoolean("pin:"+v,pref.getBoolean("pin:"+u,false)).putString("cover:"+v,pref.getString("cover:"+u,"missing"));
                        if(!u.equals(v))for(String key:new String[]{"name:","at:","n:","pin:","cover:"})p.remove(key+u);
                        p.apply();
                        if(book!=null&&book.uri.equals(u)){book.uri=v;book.title=actual;reader();}
                        else if(book==null&&!loading)library();
                        toast("Renamed to "+actual);
                    });
                }catch(Exception ex){runOnUiThread(()->{
                    if(isDestroyed())return;
                    LinearLayout l=sheet("Rename unavailable");
                    l.addView(text("This location does not allow renaming here. Save a separate copy as "+name+"?",15,muted,false));gap(l,16);
                    l.addView(chip("Save renamed copy",true,()->{dismiss();renamedCopy(u,name);}));
                });}
            });
        }));
    }
    void renamedCopy(String u,String name){
        renameSource=u;
        try{startActivityForResult(new Intent(Intent.ACTION_CREATE_DOCUMENT).addCategory(Intent.CATEGORY_OPENABLE)
            .setType("application/pdf").putExtra(Intent.EXTRA_TITLE,name),RENAME_COPY);}
        catch(Exception ex){toast("No document picker available");}
    }
    // Snapshot all edits before making a PDF for a system service or renamed copy.
    void deliver(String u,boolean print,Uri copy){
        Book current=book!=null&&book.uri.equals(u)?book:null;
        if(current!=null&&checking){toast("Please wait for the document to finish loading");return;}
        if(copy!=null&&copy.toString().equals(u)){toast("Choose a new file");return;}
        String name=title(u);
        ArrayList<Mark> edits=current==null?null:new ArrayList<>(current.marks);
        int token=serial;
        toast("Preparing PDF…");
        pdf.execute(()->{
            Book b=current;File file=null;
            try{
                if(b==null)b=new Book(getApplicationContext(),u,name,budget());
                file=SharedPdf.create(this);
                List<Mark> marks=edits==null?b.marks:edits;
                if(marks.isEmpty())java.nio.file.Files.copy(b.file.toPath(),file.toPath());
                else b.export(file,marks);
                final int count=b.count;
                final File ready=file;
                if(copy!=null){
                    try(OutputStream out=getContentResolver().openOutputStream(copy,"wt")){
                        if(out==null)throw new IOException();
                        java.nio.file.Files.copy(file.toPath(),out);
                    }
                    file.delete();
                }
                runOnUiThread(()->{
                    if(isDestroyed()||token!=serial){ready.delete();return;}
                    try{
                        if(copy!=null){toast("Renamed copy saved");open(copy.toString());}
                        else if(print)((PrintManager)getSystemService(PRINT_SERVICE)).print(name,new PdfPrint(ready,count,name),null);
                        else SharedPdf.send(this,ready,name);
                    }catch(Exception e){ready.delete();toast(print?"Android printing unavailable":"No sharing app available");}
                });
            }catch(Exception|OutOfMemoryError|LinkageError e){
                if(file!=null)file.delete();
                runOnUiThread(()->toast("Could not prepare the PDF. Check file access and space."));
            }finally{if(current==null&&b!=null)b.close();}
        });
    }
    void reveal(View v){
        if(reduced())return;v.setAlpha(.25f);v.setTranslationY(dp(8));v.animate().alpha(1).translationY(0).setDuration(180).start();
    }


    void placeHeader(FrameLayout host,Glass cap){
        int inset=dp(horizontalPhone()?12:9);
        FrameLayout.LayoutParams lp=new FrameLayout.LayoutParams(MATCH,dp(horizontalPhone()?48:54),Gravity.TOP);
        lp.setMargins(inset,dp(horizontalPhone()?5:8),inset,0);
        host.addView(cap,lp);
    }
    void reader(){
        if(book==null)return;dismiss();theme();if(pages!=null)pages.stopMotion();root.removeAllViews();
        LinearLayout body=column(),bar=row(),desk=row();root.addView(body,MATCH,MATCH);
        annotationMenus.close();sidebar=null;notes=null;tools=null;palette=null;handle=null;counter=null;star=null;
        if(!inFocus){
            button(bar,R.drawable.ic_back,"Library",this::library);
            if(wide()){ImageView logo=new ImageView(this);logo.setImageResource(R.drawable.lumen);bar.addView(logo,dp(30),dp(30));gap(bar,12);}
            TextView name=text(book.title.replaceFirst("(?i)\\.pdf$",""),16,fg,true);name.setSingleLine();name.setEllipsize(TextUtils.TruncateAt.END);fill(bar,name);
            if(wide())button(bar,R.drawable.ic_panel,"Pages",()->{showSide=!showSide;if(showSide&&!expanded())showNotes=false;reader();});
            button(bar,R.drawable.ic_search,"Find in PDF",()->find(false));
            star=button(bar,R.drawable.ic_bookmark,"Bookmark",()->{
                int p=book.page;if(!book.stars.remove(p)){book.stars.add(p);toast("Bookmarked page "+(p+1));}else toast("Bookmark removed");
                book.store();positionChanged(false);
            });
            button(bar,R.drawable.ic_notes,"Notes",()->{if(wide()){showNotes=!showNotes;if(showNotes&&!expanded())showSide=false;reader();}else noteSheet();});
            button(bar,R.drawable.ic_more,"More",this::more);
            bar.setPadding(dp(4),0,dp(4),0);
        }
        fill(body,desk);
        if(wide()&&showSide&&!inFocus){
            sidebar=column();sidebar.setPadding(dp(10),dp(10),dp(10),0);
            desk.addView(sidebar,dp(expanded()?184:164),MATCH);
        }
        center=new FrameLayout(this);desk.addView(center,new LinearLayout.LayoutParams(0,MATCH,1));
        pages=new PageCanvas(this,book);center.addView(pages,MATCH,MATCH);
        if(wide()&&showNotes&&!inFocus){
            notes=column();notes.setPadding(dp(15),dp(10),dp(15),dp(16));desk.addView(notes,dp(expanded()?254:220),MATCH);
        }
        if(!inFocus){
            Glass cap=new Glass(this,pages,false);cap.header=true;cap.addView(bar,MATCH,MATCH);placeHeader(center,cap);
            for(int i=-1;i<=1;i++){
                Glass g=new Glass(this,pages,false);
                int gravity=Gravity.BOTTOM|Gravity.CENTER_HORIZONTAL;
                int centerWidth=dp(150);
                if(i==0){
                    counter=text("",15,fg,true);counter.setGravity(Gravity.CENTER);counter.setIncludeFontPadding(false);
                    counter.setSingleLine();counter.setAutoSizeTextTypeUniformWithConfiguration(Math.round(10*guiScale),Math.round(15*guiScale),1,android.util.TypedValue.COMPLEX_UNIT_SP);
                    counter.setPadding(dp(11),0,dp(11),0);
                    bind(counter,"Page picker",this::goSheet);g.addView(counter,MATCH,MATCH);
                }else{
                    int step=i;ImageButton b=icon(i<0?R.drawable.ic_minus:R.drawable.ic_plus,i<0?"Zoom out":"Zoom in",
                        ()->pages.zoomTo(Math.round(book.zoom*5+step)/5f,pages.getWidth()/2f,pages.getHeight()/2f));
                    g.addView(b,MATCH,MATCH);
                }
                add(center,g,i==0?centerWidth:dp(48),dp(48),gravity,0,dp(horizontalPhone()?8:18));
                FrameLayout.LayoutParams p=(FrameLayout.LayoutParams)g.getLayoutParams();
                if(i<0)p.rightMargin=dp(110);else if(i>0)p.leftMargin=dp(110);
            }
            positionChanged(false);updateSide();updateNotes();
            PageCanvas owner=pages;
            center.addOnLayoutChangeListener((v,l,t,r,b,ol,ot,or,ob)->{
                if(r-l!=or-ol||b-t!=ob-ot)v.post(()->{if(owner==pages)updateTools(false);});
            });
            center.post(()->{if(owner==pages&&tools==null)updateTools(false);});
        }
    }
    void positionChanged(boolean changed){
        if(book==null||counter==null)return;
        String str=(book.page+1)+" / "+book.count+"    |    "+Math.round(book.zoom*100)+"%";
        if(!str.contentEquals(counter.getText())){counter.setText(str);counter.setContentDescription(str+". Choose a page");}
        boolean marked=book.stars.contains(book.page);
        if(marked||star.getBackground()!=null){
            star.setColorFilter(marked?accent:fg);star.setBackground(marked?shape(tint,26):null);
            if(star instanceof ClearInk.Icon)((ClearInk.Icon)star).ink=0;
        }
        if(changed&&sidebar!=null){
            handler.removeCallbacks(refreshSide);handler.postDelayed(refreshSide,160);
        }
        if(tools!=null){
            int margin=Math.max(dp(12),(int)(pages.getWidth()-pages.width)/2-dp(14));
            if(handle!=null){
                FrameLayout.LayoutParams hp=(FrameLayout.LayoutParams)handle.getLayoutParams();
                int side=Math.max(0,(int)(pages.getWidth()-pages.width)/2-dp(3));
                if((left?hp.leftMargin:hp.rightMargin)!=side){if(left)hp.leftMargin=side;else hp.rightMargin=side;handle.setLayoutParams(hp);}
            }
            FrameLayout.LayoutParams lp=(FrameLayout.LayoutParams)tools.getLayoutParams();
            if((left?lp.leftMargin:lp.rightMargin)!=margin){
                if(left)lp.leftMargin=margin;else lp.rightMargin=margin;tools.setLayoutParams(lp);
            }
        }
    }
    final Runnable refreshSide=()->{if(book!=null&&sidebar!=null)updateSide();};
    void requestPage(int index,int wanted){
        Book b=book;int cap=mode==3?1100:full()?3200:1800;
        int target=Math.min(cap,Math.max(Math.min(pages.getWidth(),cap),((wanted+255)/256)*256));
        if(requested.containsKey(index)||failed.contains(index))return;
        if(b.cache.get("page"+index)!=null&&quality.getOrDefault(index,0)>=target)return;
        requested.put(index,target);
        io.execute(()->{
            if(b.closed)return;
            if(index<b.low||index>b.high){runOnUiThread(()->{if(book==b){requested.remove(index);pages.invalidate();}});return;}
            Bitmap bm=b.render(index,target);
            runOnUiThread(()->{
                if(book!=b)return;
                requested.remove(index);
                if(bm==null)failed.add(index);
                else{
                    b.cache.put("page"+index,bm);quality.put(index,target);
                    pages.changedRatio(index,(float)bm.getHeight()/bm.getWidth());
                }
                pages.refresh();
            });
        });
    }
    void removeGlass(Glass g){if(g!=null){pages.glasses.remove(g);center.removeView(g);}}
    void updateTools(boolean animate){
        if(book==null||inFocus||center.getHeight()==0)return;
        annotationMenus.close();pages.invalidate();removeGlass(tools);removeGlass(palette);removeGlass(handle);palette=null;handle=null;
        boolean folded=tool==0;
        int selected=folded?lastTool:tool;
        tools=new Glass(this,pages,false);
        int right=left?Gravity.LEFT:Gravity.RIGHT;
        boolean landscape=horizontalPhone(),hasSize=false;
        int room=center.getHeight()-topInset()-dp(landscape?10:80);
        int total=9;
        int columns=landscape?(room>=dp(280)?2:3):(room<dp(total*44+20)?2:1);
        int rows=(total+columns-1)/columns;
        int pad=dp(columns==1?20:12);
        int size=Math.min(dp(landscape?44:wide()?48:46),Math.max(dp(44),(room-pad)/rows));
        int h=Math.min(rows*size+pad,room);
        tools.compact=columns>1;
        int margin=Math.max(dp(12),(int)(pages.getWidth()-pages.width)/2-dp(14));
        ScrollView sc=new ScrollView(this);sc.setVerticalScrollBarEnabled(false);
        Glass host=tools;
        sc.setOnScrollChangeListener((v,x,y,ox,oy)->{host.dirty=true;host.invalidate();});
        LinearLayout strip=column();strip.setGravity(Gravity.CENTER_HORIZONTAL);strip.setPadding(0,dp(5),0,dp(5));sc.addView(strip);tools.addView(sc,MATCH,MATCH);
        int[] ids={R.drawable.ic_hand,R.drawable.ic_highlight,R.drawable.ic_pen,R.drawable.ic_width,R.drawable.ic_eraser,
            R.drawable.ic_text,R.drawable.ic_image,R.drawable.ic_note,0,R.drawable.ic_undo,left?R.drawable.ic_expand:R.drawable.ic_collapse,R.drawable.ic_addtext};
        String[] names={"Hand","Highlight","Annotate",selected==Mark.ERASE?"Eraser size":"Pen size","Eraser","Edit text","Add image","Add note","Colour","Undo","Collapse tools","Add text"};
        int[] kinds={4,Mark.HIGHLIGHT,Mark.PEN,-1,Mark.ERASE,Mark.TEXT,Mark.IMAGE,-1,-1,-1,-1,Mark.ADD_TEXT};
        int count=0;LinearLayout group=null;
        for(int j:new int[]{0,2,5,11,6,7,8,9,10}){
            if(j==3&&!hasSize)continue;
            if(columns==1&&(j==8||j==10)){View line=new View(this);line.setBackgroundColor(light?0x37776699:0x45ffffff);gap(strip,2);strip.addView(line,dp(26),dp(1));gap(strip,2);}
            int i=j;
            ImageButton b=icon(ids[j],names[j],()->{
                if(i==2){annotationMenus.toggle();return;}
                annotationMenus.close();if(i==8){palette();return;}
                removeGlass(palette);palette=null;
                if((i==3||i==4)&&tool==Mark.ERASE){editor.eraserSize();return;}
                if(i==3||(i==2&&tool==Mark.PEN)){editor.strokeSize();return;}
                if(i==7){noteInput();return;}
                if(i==9){undo();return;}
                if(i==10){collapseTools();return;}
                tool=lastTool=kinds[i];selectionPulse=true;updateTools(false);
                if(i==1)toast("Tap a line or drag to highlight");
                if(i==4)toast("Drag to erase · Tap eraser again to resize");
                if(i==5)toast("Tap existing text to edit");
                if(i==11)toast("Tap anywhere to add text");
                if(i==6)toast("Tap the page to place or adjust a photo");
            });
            b.setTooltipText(names[i]);
            if(i==4)b.setOnLongClickListener(v->{editor.eraserSize();return true;});
            if(i==8){
                GradientDrawable dot=shape(inkColor(),22);dot.setStroke(dp(1),0x99333333);
                b.clearColorFilter();b.setImageDrawable(dot);b.setScaleType(ImageView.ScaleType.FIT_CENTER);
                b.setPadding(dp(11),dp(11),dp(11),dp(11));
            }
            if(kinds[i]==selected||(i==2&&(selected==Mark.ERASE||selected==Mark.HIGHLIGHT))){
                b.setBackground(shape(accent,29));b.setColorFilter(onAccent);
                if(selectionPulse&&!reduced()){
                    b.setScaleX(.78f);b.setScaleY(.78f);
                    b.animate().scaleX(1f).scaleY(1f).setDuration(310).setInterpolator(new OvershootInterpolator(2.25f)).start();
                }
                selectionPulse=false;
            }
            if(count++%columns==0){group=row();strip.addView(group,WRAP,WRAP);}
            group.addView(b,size,size);
        }
        int offset=topInset()+Math.max(0,(room-h)/2);
        add(center,tools,size*columns+dp(10),Math.max(dp(52),h),right|Gravity.TOP,margin,offset);
        if(folded){
            tools.setVisibility(View.INVISIBLE);
            handle=new Glass(this,pages,true);
            bind(handle,"Show annotation tools",()->{
                if(book.readOnly){toast("Read only");return;}
                tool=lastTool;updateTools(true);
            });
            add(center,handle,dp(48),dp(78),right|Gravity.CENTER_VERTICAL,Math.max(0,(int)(pages.getWidth()-pages.width)/2-dp(3)),0);
            handle.setOnTouchListener(new PullTools(this,tools,handle));
            if(Build.VERSION.SDK_INT>=29){
                Glass edge=handle;
                edge.post(()->{if(handle==edge)edge.setSystemGestureExclusionRects(Collections.singletonList(new Rect(0,0,edge.getWidth(),edge.getHeight())));});
            }
        }else if(animate)tools.pop();
    }
    void collapseTools(){
        if(tool==0)return;
        annotationMenus.close();lastTool=tool;tool=0;
        Glass old=tools;
        if(reduced()||old==null){updateTools(false);return;}
        old.animate().cancel();old.setPivotX(left?0:old.getWidth());old.setPivotY(old.getHeight()/2f);
        old.animate().scaleX(.28f).scaleY(.1f).alpha(0f).setDuration(172)
            .setInterpolator(new AccelerateInterpolator()).withEndAction(()->{if(old==tools&&book!=null)updateTools(false);}).start();
    }
    void palette(){
        if(palette!=null){removeGlass(palette);palette=null;return;}
        palette=new Glass(this,pages,false);String[] names={"Gold","Green","Pink","Violet","Blue","Customized selector"};
        LinearLayout col=column();col.setGravity(Gravity.CENTER_HORIZONTAL);col.setPadding(0,dp(6),0,dp(6));
        for(int i=0;i<6;i++){
            final int n=i;
            FrameLayout item=new FrameLayout(this);
            if(i==5)item.addView(new ColourWheel(this,custom,true),MATCH,MATCH);
            else{
                View dot=new View(this);GradientDrawable fill=shape(shade(i),18);fill.setStroke(dp(1),0x77333333);dot.setBackground(fill);
                add(item,dot,dp(26),dp(26),Gravity.CENTER,0,0);
            }
            if(color==i){
                GradientDrawable ring=shape(0,24);ring.setStroke(dp(2),shade(i));item.setBackground(ring);item.setSelected(true);
            }
            bind(item,names[i],()->{
                if(n==5){removeGlass(palette);palette=null;ColourWheel.show(this);}
                else chooseColour(n);
            });
            col.addView(item,dp(44),dp(44));
        }
        ScrollView sc=new ScrollView(this);sc.addView(col);palette.addView(sc,MATCH,MATCH);
        int m=left?tools.getRight()+dp(8):center.getWidth()-tools.getLeft()+dp(8);
        int room=center.getHeight()-topInset()-dp(horizontalPhone()?10:78);
        int h=Math.max(dp(52),Math.min(dp(276),room));
        add(center,palette,dp(54),h,(left?Gravity.LEFT:Gravity.RIGHT)|Gravity.TOP,m,topInset()+Math.max(0,(room-h)/2));palette.pop();
    }
    void focus(){if(book!=null&&(tool==0||tool==4||inFocus)){inFocus=!inFocus;reader();}}
    void line(Mark m){
        if(checking||book.readOnly){toast("Document is read only or still loading");return;}
        Book b=book;
        pdf.execute(()->{
            try{Mark result=b.line(m.page,m.x(0),m.y(0),m.color);
                runOnUiThread(()->{if(b==book){if(result==null)toast("Drag across the text to highlight");else addMark(result);}});
            }catch(Exception|OutOfMemoryError|LinkageError e){runOnUiThread(()->{if(book==b)toast("Drag to highlight this page");});}
        });
    }
    void addMark(Mark m){
        if(book==null||book.readOnly||checking){toast("Document is read only or still loading");return;}
        if(m.type==Mark.HIGHLIGHT&&m.size()>1&&Math.abs(m.y(0)-m.y(m.size()-1))<.013f){
            float x=m.x(m.size()-1),y=m.y(0);m.pts.subList(2,m.pts.size()).clear();m.add(x,y);
        }
        editor.checkpoint();book.marks.add(m);saveMarks();
    }
    void saveMarks(){
        editor.syncImages();book.store();pages.refresh();updateNotes();
        if(notes!=null&&notes.getChildCount()>1)reveal(notes.getChildAt(1));
    }
    void undo(){editor.undo();}
    void noteInput(){
        if(book.readOnly||checking){toast("Document is read only or still loading");return;}
        int index=book.page;LinearLayout box=sheet("Note on page "+(index+1));
        EditText t=input(box,"Write a note…");t.setMinLines(3);
        box.addView(chip("Add note",true,()->{
            String value=t.getText().toString().trim();if(value.isEmpty())return;
            Mark m=new Mark(index,Mark.NOTE,inkColor());m.text=value;
            int n=0;for(Mark old:book.marks)if(old.page==index&&old.type==Mark.NOTE)n++;
            m.add(.94f,.12f+.055f*(n%14));dismiss();addMark(m);toast("Note added");
        }));
    }


    void updateSide(){
        if(sidebar==null||book==null)return;
        sidebar.removeAllViews();LinearLayout tabs=row();
        TextView pagesTab=chip("Pages",!showOutline,()->{showOutline=false;updateSide();});
        TextView toc=chip("Outline",showOutline,()->{showOutline=true;updateSide();});
        for(TextView t:new TextView[]{pagesTab,toc}){t.setPadding(0,0,0,0);t.setTextSize(13*guiScale);fill(tabs,t);}
        sidebar.addView(tabs);gap(sidebar,12);
        if(showOutline){
            ScrollView sc=new ScrollView(this);LinearLayout items=column();sc.addView(items);fill(sidebar,sc);
            if(outline.isEmpty())items.addView(text("No outline in this file",13,muted,false));
            for(Map.Entry<String,Integer> item:outline.entrySet())action(items,0,item.getKey(),()->pages.jump(item.getValue()));
        }else fill(sidebar,thumbs(false));
    }
    ListView thumbs(boolean popup){
        ListView list=new ListView(this);list.setDivider(null);list.setVerticalScrollBarEnabled(false);
        Book b=book;int n=b.count;
        list.setAdapter(new BaseAdapter(){
            public int getCount(){return n;}
            public Integer getItem(int p){return p;}
            public long getItemId(int p){return p;}
            public View getView(int pos,View recycled,ViewGroup container){
                LinearLayout item=column();item.setGravity(Gravity.CENTER_HORIZONTAL);item.setPadding(0,dp(7),0,dp(7));
                ImageView thumb=new ImageView(MainActivity.this);thumb.setScaleType(ImageView.ScaleType.FIT_CENTER);
                thumb.setPadding(dp(4),dp(4),dp(4),dp(4));GradientDrawable border=shape(0x0f888888,6);
                if(b.page==pos)border.setStroke(dp(2),accent);thumb.setBackground(border);
                int width=dp(popup?108:101),height=Math.round(width*Math.min(1.7f,Math.max(.6f,b.ratio(pos))));
                item.addView(thumb,width,height);
                String k="thumb"+pos;Bitmap bm=b.cache.get(k);
                if(bm!=null)thumb.setImageBitmap(bm);
                else if(!b.closed)io.execute(()->{
                    if(b.closed)return;Bitmap image=b.render(pos,Math.min(width,230));
                    if(image!=null){b.cache.put(k,image);runOnUiThread(()->{if(b==book)thumb.setImageBitmap(image);});}
                });
                TextView page=text(""+(pos+1),13,pos==b.page?accent:muted,false);page.setGravity(Gravity.CENTER);
                item.addView(page,MATCH,dp(24));bind(item,"Page "+(pos+1),()->{if(b==book){if(popup)dismiss();pages.jump(pos);}});return item;
            }
        });
        list.setSelectionFromTop(b.page,dp(12));return list;
    }
    void noteList(LinearLayout col){
        ArrayList<Mark> visible=new ArrayList<>(book.embedded);visible.addAll(book.marks);
        if(visible.isEmpty())col.addView(text("Highlight a passage or add a note to keep it here.",15,muted,false));
        Collections.reverse(visible);
        for(Mark m:visible){
            LinearLayout item=column();item.setPadding(dp(14),dp(12),dp(14),dp(14));item.setBackground(shape(panel,18));
            LinearLayout title=row();TextView name=text("●  "+m.label(),13,m.type==Mark.PEN||m.type==Mark.IMAGE||m.type==Mark.TEXT?accent:m.color,true);
            if(light)name.setTextColor(accent);
            fill(title,name);title.addView(text("p. "+(m.page+1),12,muted,true));item.addView(title);
            if(!m.text.isEmpty()){gap(item,10);TextView t=text(m.text,15,fg,false);t.setMaxLines(6);t.setEllipsize(TextUtils.TruncateAt.END);item.addView(t);}
            bind(item,null,()->{dismiss();pages.jump(m.page);if(m.type==Mark.NOTE||m.type==Mark.TEXT||m.type==Mark.IMAGE)showNote(m);});
            item.setOnLongClickListener(v->{showNote(m);return true;});col.addView(item,MATCH,WRAP);gap(col,12);
        }
    }
    void showNote(Mark m){
        LinearLayout box=sheet(m.label()+" · Page "+(m.page+1));
        if(!m.text.isEmpty())box.addView(text(m.text,16,fg,false));
        if(book.embedded.contains(m)){gap(box,16);box.addView(text("Embedded in this PDF",13,muted,false));return;}
        if(m.type==Mark.TEXT)action(box,R.drawable.ic_text,"Edit text",()->editor.text(m,m));
        if(m.type==Mark.IMAGE)action(box,R.drawable.ic_image,"Adjust image",()->editor.adjust(m));
        action(box,R.drawable.ic_close,"Remove this "+m.label().toLowerCase(Locale.ROOT),()->{editor.checkpoint();book.marks.remove(m);saveMarks();});
    }
    void updateNotes(){
        if(notes==null||book==null)return;
        notes.removeAllViews();LinearLayout header=row();fill(header,text("Notes",20,fg,true));
        button(header,R.drawable.ic_close,"Close notes",()->{showNotes=false;reader();});notes.addView(header);gap(notes,8);
        ScrollView sc=new ScrollView(this);LinearLayout list=column();sc.addView(list);fill(notes,sc);noteList(list);gap(notes,10);
        notes.addView(chip("＋   Add note",false,this::noteInput),MATCH,dp(46));
    }
    void noteSheet(){LinearLayout box=sheet("Notes & highlights");box.addView(chip("＋   Add note",false,this::noteInput));gap(box,16);noteList(box);}
    void goSheet(){
        LinearLayout box=sheet("Pages");LinearLayout entry=row();EditText number=input(null,"Page 1 to "+book.count);number.setInputType(android.text.InputType.TYPE_CLASS_NUMBER);
        fill(entry,number);entry.addView(chip("Go",true,()->{
            try{int p=Integer.parseInt(number.getText().toString());if(p<=0||p>book.count)throw new NumberFormatException();dismiss();pages.jump(p-1);}
            catch(Exception e){number.setError("Enter a page from 1 to "+book.count);}
        }));box.addView(entry);gap(box,8);
        action(box,R.drawable.ic_expand,"Reset zoom to 100%",()->pages.zoomTo(1,pages.getWidth()/2f,pages.getHeight()/2f));
        if(!outline.isEmpty())action(box,R.drawable.ic_panel,"Document outline",()->{
            LinearLayout l=sheet("Outline");for(Map.Entry<String,Integer> e:outline.entrySet())action(l,0,e.getKey(),()->pages.jump(e.getValue()));
        });
        ListView list=thumbs(true);
        list.setOnTouchListener((v,e)->{v.getParent().requestDisallowInterceptTouchEvent(true);return false;});
        box.addView(list,MATCH,dp(Math.min(360,getResources().getConfiguration().screenHeightDp/3)));
    }
    void more(){
        LinearLayout l=sheet("Reading tools");
        action(l,R.drawable.ic_download,"Save a copy",this::saveAs);
        action(l,R.drawable.ic_share,"Share PDF",()->deliver(book.uri,false,null));
        action(l,R.drawable.ic_print,"Print",()->deliver(book.uri,true,null));
        action(l,R.drawable.ic_pen,"Rename PDF",()->rename(book.uri));
        action(l,R.drawable.ic_panel,"Pages and outline",this::goSheet);
        action(l,R.drawable.ic_bookmark,"Bookmarks",()->{
            LinearLayout box=sheet("Bookmarks");if(book.stars.isEmpty())box.addView(text("Tap the bookmark icon to save a page.",16,muted,false));
            for(int p:book.stars)action(box,R.drawable.ic_bookmark,"Page "+(p+1),()->pages.jump(p));
        });
        action(l,R.drawable.ic_focus,"Focus mode",()->{tool=0;focus();toast("Tap the page to bring back controls");});
        action(l,R.drawable.ic_file,"Open another PDF",this::pick);
        action(l,R.drawable.ic_gear,"Settings",this::settings);
        l.addView(text("Edits are kept locally. Save a copy to include your changes in a new PDF.",13,muted,false));
    }
    void saveAs(){
        if(checking||book.readOnly){toast("This file is still loading or read only");return;}
        Intent i=new Intent(Intent.ACTION_CREATE_DOCUMENT).addCategory(Intent.CATEGORY_OPENABLE).setType("application/pdf");
        i.putExtra(Intent.EXTRA_TITLE,book.title.replaceFirst("(?i)\\.pdf$","")+" - LUMEN.pdf");
        try{startActivityForResult(i,SAVE);}catch(Exception e){toast("No document picker available");}
    }
    void saveCopy(Uri destination){
        Book b=book;
        if(destination.toString().equals(b.uri)){toast("Choose a new file");return;}
        ArrayList<Mark> edits=new ArrayList<>(b.marks);toast("Preparing copy…");
        pdf.execute(()->{
            File temp=null;
            try{
                temp=File.createTempFile("copy-",".pdf",getCacheDir());
                b.export(temp,edits);
                try(InputStream in=new FileInputStream(temp);OutputStream out=getContentResolver().openOutputStream(destination,"wt")){
                    if(out==null)throw new IOException();byte[] bytes=new byte[32768];int k;
                    while((k=in.read(bytes))!=-1)out.write(bytes,0,k);
                }
                runOnUiThread(()->toast("PDF copy saved"));
            }catch(Exception|OutOfMemoryError|LinkageError e){runOnUiThread(()->toast("Could not save copy. Your local edits are still here."));}
            finally{if(temp!=null)temp.delete();}
        });
    }
    void find(boolean library){
        LinearLayout box=sheet(library?"Find a document":"Find in document");EditText query=input(box,"Search…");query.setSingleLine(true);
        LinearLayout results=column();TextView submit=chip("Search",true,()->{
            String q=query.getText().toString().trim();if(q.isEmpty())return;
            results.removeAllViews();
            if(library){
                for(String src:recent)if(title(src).toLowerCase(Locale.ROOT).contains(q.toLowerCase(Locale.ROOT)))action(results,R.drawable.ic_file,title(src),()->open(src));
                if(results.getChildCount()==0)results.addView(text("No matches",14,muted,false));
            }else{
                Book b=book;List<Mark> snapshot=new ArrayList<>(b.marks);Dialog current=sheet;results.addView(text("Searching…",15,muted,false));
                pdf.execute(()->{
                    try{
                        Map<String,Integer> hits=b.search(q,snapshot);
                        runOnUiThread(()->{
                            if(sheet!=current||book!=b||!q.equals(query.getText().toString().trim()))return;
                            results.removeAllViews();
                            if(hits.isEmpty())results.addView(text("No matching text. Scanned pages may not be searchable.",15,muted,false));
                            for(Map.Entry<String,Integer> m:hits.entrySet())action(results,0,m.getKey(),()->pages.jump(m.getValue()));
                        });
                    }catch(Exception|OutOfMemoryError|LinkageError ex){runOnUiThread(()->{results.removeAllViews();results.addView(text("Text search is unavailable.",14,muted,false));});}
                });
            }
        });
        query.setImeOptions(android.view.inputmethod.EditorInfo.IME_ACTION_SEARCH);
        query.setOnEditorActionListener((v,id,e)->{submit.performClick();return true;});
        box.addView(submit);gap(box,14);box.addView(results);
    }
    void settings(){
        LinearLayout box=sheet("Settings");box.addView(text("Appearance",15,fg,true));gap(box,9);
        LinearLayout themes=row();
        for(String label:new String[]{"Dark","Light"}){boolean isLight=label.equals("Light");
            fill(themes,chip(label,light==isLight,()->{light=isLight;apply();}));gap(themes,4);}
        box.addView(themes);gap(box,18);box.addView(text("Performance",15,fg,true));gap(box,10);
        LinearLayout modes=row();
        for(int i=0;i<MODES.length;i++){int m=i;TextView b=chip(MODES[i],i==mode,()->{mode=m;apply();});b.setPadding(0,0,0,0);fill(modes,b);gap(modes,3);}
        box.addView(modes);gap(box,8);
        box.addView(text(full()?"Liquid Glass is active. The controls refract only the page beneath them.":mode==3?"Eco uses solid controls, a smaller page cache and reduced motion.":"Solid controls and a smaller page cache.",14,muted,false));
        gap(box,12);
        action(box,R.drawable.ic_panel,left?"Move tools to right edge":"Move tools to left edge",()->{left=!left;apply();});
        action(box,quiet?R.drawable.ic_check:R.drawable.ic_sun,quiet?"Reduced motion on":"Reduce motion",()->{quiet=!quiet;apply();});
        gap(box,10);box.addView(text("LUMEN PDF   ·   Android 0.3.0\nFiles and edits stay on this device.",13,muted,false));
    }
    void apply(){
        pref.edit().putBoolean("light",light).putBoolean("left",left).putInt("mode",mode).putBoolean("quiet",quiet).apply();
        dismiss();theme();if(book!=null){book.cache.resize(budget());reader();}else library();settings();
    }
    LinearLayout sheet(String title){
        dismiss();sheet=new Dialog(this,android.R.style.Theme_Material_Dialog_NoActionBar);
        ScrollView sc=new ScrollView(this);
        LinearLayout l=column();l.setPadding(dp(21),dp(12),dp(21),dp(27));sc.addView(l);
        sc.setBackground(shape(bg,27));sc.setClipToOutline(true);
        LinearLayout head=row();fill(head,text(title,21,fg,true));button(head,R.drawable.ic_close,"Close",this::dismiss);l.addView(head);gap(l,12);
        sheet.setContentView(sc);Window w=sheet.getWindow();
        w.setBackgroundDrawable(new ColorDrawable(Color.TRANSPARENT));w.setGravity(wide()||horizontalPhone()?Gravity.CENTER:Gravity.BOTTOM);
        w.setDimAmount(.44f);w.setSoftInputMode(WindowManager.LayoutParams.SOFT_INPUT_ADJUST_RESIZE);
        sheet.setCanceledOnTouchOutside(true);sheet.show();w.setLayout(wide()||horizontalPhone()?dp(Math.min(470,available()-20)):MATCH,WRAP);
        reveal(sc);return l;
    }
    EditText input(LinearLayout box,String hint){
        EditText t=new EditText(this);t.setTextColor(fg);t.setHint(hint);t.setHintTextColor(muted);t.setTextSize(16*guiScale);
        t.setBackground(shape(panel,14));t.setPadding(dp(13),dp(13),dp(13),dp(13));t.setFilters(new InputFilter[]{new InputFilter.LengthFilter(1500)});
        if(box!=null){box.addView(t);gap(box,12);}return t;
    }
    void action(LinearLayout l,int id,String name,Runnable run){
        LinearLayout item=row();item.setMinimumHeight(dp(53));
        if(id!=0){ImageView ic=new ImageView(this);ic.setImageResource(id);ic.setColorFilter(accent);item.addView(ic,dp(22),dp(22));gap(item,14);}
        TextView t=text(name,16,fg,false);t.setPadding(0,dp(9),0,dp(9));fill(item,t);
        bind(item,name,()->{dismiss();run.run();});l.addView(item,MATCH,WRAP);
    }
    @Override public void onBackPressed(){
        if(annotationMenus.back())return;
        if(palette!=null&&book!=null){removeGlass(palette);palette=null;}
        else if(inFocus&&book!=null)focus();
        else if(book!=null&&tool!=0){collapseTools();}
        else if(book!=null||loading)library();else super.onBackPressed();
    }
}

