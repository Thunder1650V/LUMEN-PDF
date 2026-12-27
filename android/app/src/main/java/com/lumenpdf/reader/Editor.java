package com.lumenpdf.reader;

import android.content.*;
import android.graphics.*;
import android.net.Uri;
import android.os.*;
import android.view.*;
import android.widget.*;
import java.io.*;
import java.util.*;

// The history holds immutable mark references. A drag with the eraser is one operation.
final class Editor {
    final MainActivity a;
    final ArrayDeque<ArrayList<Mark>> history=new ArrayDeque<>();
    ArrayList<Mark> erased;
    Mark pending;
    String expected;
    boolean busy;
    android.app.Dialog draft;
    void watchDraft(){
        draft=a.sheet;
        draft.setOnDismissListener(d->{if(d==draft)draft=null;});
    }
    Editor(MainActivity a){this.a=a;}
    void reset(){history.clear();erased=null;busy=false;}
    void checkpoint(){push(new ArrayList<>(a.book.marks));}
    void push(ArrayList<Mark> before){history.addLast(before);if(history.size()>32)history.removeFirst();}
    void undo(){
        if(!history.isEmpty()){a.book.marks.clear();a.book.marks.addAll(history.removeLast());}
        else if(!a.book.marks.isEmpty())a.book.marks.remove(a.book.marks.size()-1);
        else{a.toast("No edits to undo");return;}
        a.saveMarks();
    }
    void replace(Mark old,Mark next){
        if(a.book==null||a.book.readOnly||a.checking)return;
        a.dismiss();
        int index=a.book.marks.indexOf(old);
        if(index<0)a.addMark(next);
        else{checkpoint();a.book.marks.set(index,next);a.saveMarks();}
    }
    void slider(LinearLayout box,String label,int min,int max,int initial,String suffix,java.util.function.IntConsumer listener){
        TextView title=a.text("",15,a.fg,true);box.addView(title);
        SeekBar bar=new SeekBar(a);bar.setContentDescription(label);bar.setMax(max-min);bar.setProgress(Math.max(0,Math.min(max-min,initial-min)));
        bar.setOnSeekBarChangeListener(new SeekBar.OnSeekBarChangeListener(){
            public void onStartTrackingTouch(SeekBar v){}
            public void onStopTrackingTouch(SeekBar v){}
            public void onProgressChanged(SeekBar v,int progress,boolean user){
                title.setText(label+"   ·   "+(min+progress)+suffix);listener.accept(progress+min);
            }
        });
        title.setText(label+"   ·   "+(min+bar.getProgress())+suffix);
        box.addView(bar,-1,a.dp(48));
    }
    void eraserSize(){
        LinearLayout box=a.sheet("Eraser size");watchDraft();
        int[] width={a.eraser};
        View sample=new View(a){
            final Paint p=new Paint(3);
            protected void onDraw(Canvas c){
                p.setColor(0xff8761ee);p.setStrokeWidth(a.dp(6));p.setStrokeCap(Paint.Cap.ROUND);
                float x=getWidth()*.5f,y=getHeight()*.5f,r=a.pageDp(width[0]/2f);
                p.setStyle(Paint.Style.FILL);c.drawLine(x*.27f,y,x*1.73f,y,p);
                p.setColor(Color.WHITE);c.drawCircle(x,y,r,p);
                p.setStyle(Paint.Style.STROKE);p.setStrokeWidth(a.dp(1));p.setColor(0xff332656);c.drawCircle(x,y,r,p);
            }
        };
        sample.setBackground(a.shape(0xffefecfb,16));box.addView(sample,-1,a.pageDp(84));a.gap(box,14);
        slider(box,"Diameter",6,72,width[0]," dp",n->{width[0]=n;sample.invalidate();});
        box.addView(a.text("Removes whole strokes and objects that touch the circle.",14,a.muted,false));a.gap(box,12);
        box.addView(a.chip("Use eraser",true,()->{
            a.eraser=width[0];a.pref.edit().putInt("eraser",a.eraser).apply();
            a.dismiss();a.tool=a.lastTool=Mark.ERASE;a.updateTools(false);
        }));
    }
    void strokeSize(){
        LinearLayout box=a.sheet("Pen size");watchDraft();
        int[] width={a.penSize};
        View sample=new View(a){
            final Paint p=new Paint(Paint.ANTI_ALIAS_FLAG);
            protected void onDraw(Canvas c){
                p.setColor(a.color==5?a.custom:MainActivity.INKS[a.color]);p.setStrokeCap(Paint.Cap.ROUND);
                p.setStrokeWidth(width[0]*a.pages.width/667f);c.drawLine(getWidth()*.14f,getHeight()/2f,getWidth()*.86f,getHeight()/2f,p);
            }
        };
        sample.setBackground(a.shape(0xfffaf9fc,16));box.addView(sample,-1,a.dp(78));a.gap(box,18);
        slider(box,"Stroke width",1,24,width[0],"",n->{width[0]=n;sample.invalidate();});
        a.gap(box,10);box.addView(a.chip("Use pen",true,()->{
            a.penSize=width[0];a.pref.edit().putInt("width",a.penSize).apply();a.dismiss();
            a.tool=a.lastTool=Mark.PEN;a.updateTools(false);
        }));
    }
    static boolean touches(Mark m,float x,float y,float aspect,float radius){
        if(m.type==Mark.IMAGE){
            float dx=Math.max(0,Math.max(m.x(0)-x,x-m.x(1))),dy=Math.max(0,Math.max(m.y(0)-y,y-m.y(1)))*aspect;
            return dx*dx+dy*dy<=radius*radius;
        }
        if(m.type==Mark.TEXT){
            Paint p=new Paint();p.setTextSize(1000);p.setTypeface(m.face());
            float h=m.textSize();
            return (x>=m.x(0)-radius&&x<=m.x(0)+p.measureText(m.text)*h/1000+radius&&
                (y-m.y(0))*aspect>=-h-radius&&(y-m.y(0))*aspect<h*.3f+radius)||
                (m.size()>=3&&x>=m.x(1)&&x<=m.x(2)&&y>=m.y(1)&&y<=m.y(2));
        }
        float reach=radius+(m.type==Mark.NOTE?.019f:m.thickness()*(m.type==Mark.PEN&&m.nib>=4?1.4f:.5f));
        float dx=x-m.x(0),dy=(y-m.y(0))*aspect;
        if(dx*dx+dy*dy<reach*reach)return true;
        for(int i=1;i<m.size();i++){
            float vx=m.x(i)-m.x(i-1),vy=(m.y(i)-m.y(i-1))*aspect;
            float t=Math.min(1,Math.max(0,(dx*vx+dy*vy)/Math.max(1e-10f,vx*vx+vy*vy)));
            float px=dx-t*vx,py=dy-t*vy;
            if(px*px+py*py<reach*reach)return true;
            dx-=vx;dy-=vy;
        }
        return false;
    }
    void erase(int page,float x,float y){
        List<Mark> marks=a.book.marks;
        for(int i=marks.size()-1;i>=0;i--){
            Mark m=marks.get(i);
            if(m.page==page&&touches(m,x,y,a.book.ratio(page),a.pageDp(a.eraser/2f)/a.pages.width)){
                if(erased==null)erased=new ArrayList<>(marks);
                marks.remove(i);a.pages.refresh();break;
            }
        }
    }
    void finishErase(boolean cancel){
        if(erased==null||a.book==null)return;
        if(cancel){a.book.marks.clear();a.book.marks.addAll(erased);a.pages.refresh();}
        else{for(Mark m:erased)if(m.type==Mark.IMAGE&&!a.book.marks.contains(m))m.preview=null;push(erased);a.saveMarks();}
        erased=null;
    }
    void tap(Mark point){
        Book book=a.book;
        if(busy||a.checking||book.readOnly){a.toast("Document busy or read only");return;}
        if(point.type==Mark.ADD_TEXT){insertText(point);return;}
        for(int i=book.marks.size()-1;i>=0;i--){
            Mark m=book.marks.get(i);
            if(m.page==point.page&&m.type==point.type&&touches(m,point.x(0),point.y(0),book.ratio(m.page),0)){
                if(m.type==Mark.TEXT)text(m,m);else adjust(m);
                return;
            }
        }
        if(point.type==Mark.IMAGE){
            pending=point;expected=book.id;
            Intent i=new Intent(Intent.ACTION_OPEN_DOCUMENT).setType("image/*").addCategory(Intent.CATEGORY_OPENABLE);
            try{a.startActivityForResult(i,MainActivity.IMAGE);}catch(Exception ex){a.toast("No image picker available");}
            return;
        }
        busy=true;
        a.pdf.execute(()->{
            Mark match=null;
            try{match=TextEdit.target(book,point);}catch(Exception|OutOfMemoryError|LinkageError ignored){}
            Mark line=match;
            a.runOnUiThread(()->{
                if(a.book!=book)return;
                busy=false;
                if(line!=null){
                    for(Mark old:book.marks)if(old.page==line.page&&old.ops.equals(line.ops)){text(old,old);return;}
                    Bitmap bm=book.cache.get("page"+line.page);
                    if(bm!=null)line.paper=bm.getPixel(Math.max(0,Math.min(bm.getWidth()-1,(int)(line.x(1)*bm.getWidth())-2)),Math.max(0,Math.min(bm.getHeight()-1,(int)(line.y(0)*bm.getHeight()))));
                    text(line,null);
                }else{
                    LinearLayout none=a.sheet("No editable text here");
                    none.addView(a.text("Tap a horizontal text line or add a new text object here.",15,a.muted,false));a.gap(none,14);
                    none.addView(a.chip("Add text here",true,()->insertText(point)));
                }
            });
        });
    }
    void insertText(Mark at){
        Mark m=new Mark(at.page,Mark.TEXT,0xff1f1b2a);
        m.pageWidth=a.book.pageWidths[at.page];if(m.pageWidth<=0)m.pageWidth=600;
        m.unit=a.pref.getInt("fontSize",16)/m.pageWidth;
        m.family=a.pref.getInt("fontFamily",1);m.style=a.pref.getInt("fontStyle",0);
        m.add(Math.min(at.x(0),.93f),Math.min(.985f,Math.max(at.y(0),m.unit/a.book.ratio(at.page))));
        text(m,null);
    }
    void text(Mark source,Mark old){
        Mark m=source.copy();
        boolean replace=!m.ops.isEmpty();
        LinearLayout box=a.sheet(replace?"Edit PDF text":old==null?"Add text":"Edit text");
        watchDraft();
        EditText value=a.input(box,"Enter text");value.setSingleLine(true);value.setText(m.text);
        value.setSelectAllOnFocus(true);value.setContentDescription("Text to apply");
        value.setImeOptions(android.view.inputmethod.EditorInfo.IME_ACTION_DONE);
        LinearLayout format=a.row();box.addView(format);a.gap(box,12);
        TextView[] styles=new TextView[3];
        String[] labels={"Bold","Italic","Underline"};
        String[] names={"Liberation Sans","Helvetica","Times","Courier","Original"};
        String original=m.fontName.replaceFirst("^[A-Z]{6}\\+","");
        if(!original.isEmpty())names[4]="Original · "+original;
        LinearLayout fontList=a.row();
        HorizontalScrollView scroll=new HorizontalScrollView(a);scroll.setHorizontalScrollBarEnabled(false);
        scroll.addView(fontList);box.addView(scroll);a.gap(box,14);
        ArrayList<TextView> families=new ArrayList<>();
        Runnable display=()->{
            value.setTypeface(m.face());
            value.setPaintFlags((value.getPaintFlags()&~Paint.UNDERLINE_TEXT_FLAG)|((m.style&4)==0?0:Paint.UNDERLINE_TEXT_FLAG));
            for(int i=0;i<3;i++){
                boolean yes=(m.style&(1<<i))!=0;
                styles[i].setSelected(yes);styles[i].setTextColor(yes?a.onAccent:a.accent);
                styles[i].setBackground(a.shape(yes?a.accent:a.tint,22));
            }
            for(TextView choice:families){
                boolean yes=((Integer)choice.getTag())==m.family;
                choice.setSelected(yes);choice.setBackground(a.shape(yes?a.accent:a.panel,22));
                choice.setTextColor(yes?a.onAccent:a.fg);
            }
        };
        for(int j=0;j<3;j++){
            int bit=1<<j;TextView t=a.chip(new String[]{"B","I","U"}[j],false,()->{
                m.style^=bit;
                if(m.family==4&&(m.style&3)!=m.originalStyle){
                    String family=m.fontName.toLowerCase(Locale.ROOT);
                    m.family=family.contains("times")||family.contains("serif")?2:family.contains("courier")||family.contains("mono")?3:1;
                }
                display.run();
            });
            styles[j]=t;t.setContentDescription(labels[j]);t.setTooltipText(labels[j]);t.setTextSize(18*a.guiScale);
            if(j==2)t.setPaintFlags(t.getPaintFlags()|Paint.UNDERLINE_TEXT_FLAG);else t.setTypeface(Typeface.DEFAULT,bit);
            if(j>0)a.gap(format,6);a.fill(format,t);
        }
        for(int j:new int[]{4,1,2,3,0}){
            if(j==4&&m.fontKey.isEmpty())continue;
            int id=j;
            TextView t=a.chip(names[id],false,()->{m.family=id;if(id==4)m.style=(m.style&4)|m.originalStyle;display.run();});
            t.setTag(id);t.setSingleLine(true);t.setMaxWidth(a.dp(250));t.setEllipsize(android.text.TextUtils.TruncateAt.END);
            t.setTypeface(id==2?Typeface.SERIF:id==3?Typeface.MONOSPACE:Typeface.SANS_SERIF);
            fontList.addView(t,-2,a.dp(44));families.add(t);a.gap(fontList,6);
        }
        display.run();
        for(TextView f:families)if(f.isSelected())scroll.post(()->scroll.scrollTo(Math.max(0,f.getLeft()-a.dp(18)),0));
        int initial=Math.max(1,Math.round(m.pageWidth*m.unit));
        if(initial>1000)initial=1000;
        slider(box,"Font size",Math.min(6,initial),Math.max(96,initial),initial," pt",n->m.unit=n/m.pageWidth);
        CheckBox selected=new CheckBox(a);selected.setText("Use selected colour");selected.setTextColor(a.fg);
        LinearLayout colours=a.row();a.fill(colours,selected);
        View dot=new View(a);dot.setBackground(a.shape(a.inkColor(),12));colours.addView(dot,a.dp(22),a.dp(22));box.addView(colours);
        box.addView(a.text(replace?"Leave empty to remove this text. Unavailable glyphs use a fallback font.":"The text fits on one line within the page.",14,a.muted,false));
        a.gap(box,14);
        TextView apply=a.chip("Apply",true,()->{
            String next=value.getText().toString().replaceAll("[\\r\\n\\t]"," ");
            if(next.trim().isEmpty()){
                if(!replace){value.setError("Enter some text");return;}
                next="";
            }
            Mark output=new Mark(m.page,Mark.TEXT,selected.isChecked()?a.inkColor():m.color);
            output.pts.addAll(m.pts);output.unit=m.unit;output.text=next;output.ops=m.ops;output.paper=m.paper;
            output.pageWidth=m.pageWidth;output.style=m.style;output.originalStyle=m.originalStyle;
            output.family=m.family;output.fontKey=m.fontKey;output.fontName=m.fontName;
            if(!replace)a.pref.edit().putInt("fontSize",Math.round(m.unit*m.pageWidth)).putInt("fontFamily",m.family).putInt("fontStyle",m.style).apply();
            replace(old,output);
        });
        value.setOnEditorActionListener((v,id,e)->{apply.performClick();return true;});
        box.addView(apply);
    }
    void persist(Bundle b){
        if(pending==null)return;
        b.putString("imageFor",expected);b.putString("point",pending.save().toString());
    }
    void restore(Bundle b){
        try{expected=b.getString("imageFor");pending=new Mark(new org.json.JSONArray(b.getString("point","")));}catch(Exception ignored){}
    }
    static Bitmap decode(ContentResolver resolver,Uri uri)throws IOException{
        if(Build.VERSION.SDK_INT>=28){
            return ImageDecoder.decodeBitmap(ImageDecoder.createSource(resolver,uri),(decoder,info,src)->{
                decoder.setAllocator(ImageDecoder.ALLOCATOR_SOFTWARE);
                int w=info.getSize().getWidth(),h=info.getSize().getHeight();
                float k=Math.min(1,1600f/Math.max(w,h));
                decoder.setTargetSize(Math.max(1,(int)(w*k)),Math.max(1,(int)(h*k)));
            });
        }
        BitmapFactory.Options opts=new BitmapFactory.Options();opts.inJustDecodeBounds=true;
        try(InputStream in=resolver.openInputStream(uri)){BitmapFactory.decodeStream(in,null,opts);}
        opts.inJustDecodeBounds=false;opts.inSampleSize=1;
        while(Math.max(opts.outWidth,opts.outHeight)/opts.inSampleSize>1600)opts.inSampleSize*=2;
        try(InputStream in=resolver.openInputStream(uri)){return BitmapFactory.decodeStream(in,null,opts);}
    }
    static void loadPreview(Book b,Mark m)throws IOException{
        BitmapFactory.Options o=new BitmapFactory.Options();o.inJustDecodeBounds=true;
        String path=b.imageFile(m.asset).getPath();BitmapFactory.decodeFile(path,o);o.inSampleSize=1;
        while(Math.max(o.outWidth,o.outHeight)/o.inSampleSize>650)o.inSampleSize*=2;
        o.inJustDecodeBounds=false;m.preview=BitmapFactory.decodeFile(path,o);
    }
    void syncImages(){
        Book b=a.book;
        if(b==null||a.pages==null||a.pages.width<=0)return;
        for(Mark m:b.marks)if(m.type==Mark.IMAGE){
            if(m.page<b.low||m.page>b.high)m.preview=null;
            else if(m.preview==null&&!m.fetching&&!m.unavailable)fetch(b,m,false);
        }
    }
    void fetch(Book b,Mark m,boolean adjust){
        m.fetching=true;Mark temp=m.copy();
        a.io.execute(()->{
            if(b.closed)return;
            try{loadPreview(b,temp);}catch(IOException|RuntimeException|OutOfMemoryError ignored){}
            a.runOnUiThread(()->{
                m.fetching=false;
                if(a.book!=b)return;
                if(temp.preview==null){m.unavailable=true;a.toast("Image unavailable");return;}
                if(adjust||m.page>=b.low&&m.page<=b.high)m.preview=temp.preview;
                a.pages.refresh();
                if(adjust&&b.marks.contains(m))image(m,m);
            });
        });
    }
    void adjust(Mark m){
        if(m.preview==null)fetch(a.book,m,true);else image(m,m);
    }
    void imagePicked(Uri uri){
        Mark m=pending;pending=null;Book book=a.book;
        if(m==null||book==null||!book.id.equals(expected))return;
        busy=true;
        a.io.execute(()->{
            try{
                Bitmap bitmap=decode(a.getContentResolver(),uri);
                if(bitmap==null)throw new IOException();
                boolean alpha=bitmap.hasAlpha();m.asset=UUID.randomUUID()+(alpha?".png":".jpg");
                if(!book.images.isDirectory()&&!book.images.mkdirs())throw new IOException();
                try(OutputStream out=new FileOutputStream(book.imageFile(m.asset))){
                    if(!bitmap.compress(alpha?Bitmap.CompressFormat.PNG:Bitmap.CompressFormat.JPEG,91,out))throw new IOException();
                }finally{bitmap.recycle();}
                loadPreview(book,m);if(m.preview==null)throw new IOException();
                a.runOnUiThread(()->{if(a.book==book){busy=false;image(m,null);}});
            }catch(Exception|OutOfMemoryError ex){a.runOnUiThread(()->{if(a.book==book){busy=false;a.toast("Could not read this image");}});}
        });
    }
    void removePhoto(Mark m){
        if(a.book==null||a.book.readOnly||a.checking||!a.book.marks.contains(m))return;
        checkpoint();a.book.marks.remove(m);m.preview=null;a.saveMarks();a.toast("Photo removed · Undo to restore");
    }
    void image(Mark source,Mark old){
        if(source.preview==null){a.toast("Image unavailable");return;}
        Mark m=source.copy();
        LinearLayout box=a.sheet(old==null?"Add image":"Adjust image");
        watchDraft();
        float ratio=a.book.ratio(m.page);
        class Placement extends View{
            final RectF page=new RectF();final Paint p=new Paint(3);
            float x=old==null?m.x(0):(m.x(0)+m.x(1))/2;
            float y=old==null?m.y(0):(m.y(0)+m.y(1))/2;
            float span=old==null?.38f:m.x(1)-m.x(0);
            Placement(){super(a);setContentDescription("Drag to position the image");}
            void position(){
                float aspect=m.crop.height()*m.preview.getHeight()/(m.crop.width()*m.preview.getWidth()*ratio);
                float w=Math.min(span,.98f/aspect),h=w*aspect;
                float l=Math.max(0,Math.min(1-w,x-w/2)),t=Math.max(0,Math.min(1-h,y-h/2));
                m.pts.clear();m.add(l,t);m.add(l+w,t+h);invalidate();
            }
            protected void onDraw(Canvas c){
                float w=Math.min(getWidth(),getHeight()/ratio);
                page.set((getWidth()-w)/2,(getHeight()-w*ratio)/2,(getWidth()+w)/2,(getHeight()+w*ratio)/2);
                p.setColor(Color.WHITE);c.drawRect(page,p);
                Bitmap bm=a.book.cache.get("page"+m.page);
                if(bm!=null)c.drawBitmap(bm,null,page,p);
                for(Mark other:a.book.marks)if(other.page==m.page&&other!=old)other.draw(c,page,p);
                p.setColor(0xff9572fa);p.setStrokeWidth(1.5f);
                if(Math.abs((m.x(0)+m.x(1))/2-.5f)<.002)c.drawLine(page.centerX(),page.top,page.centerX(),page.bottom,p);
                if(Math.abs((m.y(0)+m.y(1))/2-.5f)<.002)c.drawLine(page.left,page.centerY(),page.right,page.centerY(),p);
                m.draw(c,page,p);
                p.setStyle(Paint.Style.STROKE);p.setStrokeWidth(a.dp(1.5f));p.setColor(0xff8a60fa);
                c.drawRect(page.left+m.x(0)*w,page.top+m.y(0)*page.height(),page.left+m.x(1)*w,page.top+m.y(1)*page.height(),p);
                p.setStyle(Paint.Style.FILL);
            }
            public boolean onTouchEvent(MotionEvent e){
                getParent().requestDisallowInterceptTouchEvent(e.getActionMasked()!=MotionEvent.ACTION_UP&&e.getActionMasked()!=MotionEvent.ACTION_CANCEL);
                x=(e.getX()-page.left)/page.width();y=(e.getY()-page.top)/page.height();
                if(Math.abs(x-.5f)*page.width()<a.dp(5))x=.5f;
                if(Math.abs(y-.5f)*page.height()<a.dp(5))y=.5f;
                position();return true;
            }
        }
        Placement p=new Placement();p.position();
        LinearLayout place=a.column(),cropBox=a.column();box.addView(place);box.addView(cropBox);
        cropBox.setVisibility(View.GONE);
        int height=a.getResources().getConfiguration().screenHeightDp;
        LinearLayout head=a.row();a.fill(head,a.text("Drag to position on the page",14,a.muted,false));
        TextView remove=a.chip("×  Remove",false,()->{a.dismiss();if(old!=null)removePhoto(old);});
        remove.setContentDescription("Remove photo");head.addView(remove);place.addView(head);a.gap(place,8);
        place.addView(p,-1,a.dp(Math.max(142,Math.min(340,height/2))));a.gap(place,8);
        slider(place,"Image width",5,100,Math.round(100*p.span),"%",n->{p.span=n*.01f;p.position();});
        LinearLayout controls=a.row();place.addView(controls);
        TextView dimensions=a.text("",14,a.fg,true);cropBox.addView(dimensions);a.gap(cropBox,10);
        CropView crop=new CropView(a,m,dimensions);
        cropBox.addView(crop,-1,a.dp(Math.max(156,Math.min(390,height-252))));a.gap(cropBox,10);
        cropBox.addView(a.text("Drag edges or corners to crop. Drag the grid to move it.",14,a.muted,false));a.gap(cropBox,12);
        Runnable placement=()->{cropBox.setVisibility(View.GONE);place.setVisibility(View.VISIBLE);p.position();a.reveal(place);};
        LinearLayout cropButtons=a.row();cropBox.addView(cropButtons);
        a.fill(cropButtons,a.chip("Reset",false,crop::reset));a.gap(cropButtons,6);
        a.fill(cropButtons,a.chip("Cancel",false,placement));a.gap(cropButtons,6);
        a.fill(cropButtons,a.chip("Crop",true,()->{m.crop.set(crop.crop);placement.run();}));
        a.fill(controls,a.chip("Crop photo",false,()->{
            crop.crop.set(m.crop);crop.update();place.setVisibility(View.GONE);cropBox.setVisibility(View.VISIBLE);a.reveal(cropBox);
        }));a.gap(controls,8);
        Book owner=a.book;
        if(old==null)a.sheet.setOnDismissListener(d->{
            if(draft==d)draft=null;
            if(!owner.marks.contains(m))try{owner.imageFile(m.asset).delete();}catch(IOException ignored){}
        });
        a.fill(controls,a.chip(old==null?"Insert image":"Apply changes",true,()->{
            if(old==null){a.sheet.setOnDismissListener(null);draft=null;}replace(old,m);
        }));
    }
}
