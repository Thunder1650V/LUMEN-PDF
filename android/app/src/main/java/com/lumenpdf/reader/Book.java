package com.lumenpdf.reader;

import android.content.*;
import android.graphics.*;
import android.graphics.pdf.PdfRenderer;
import android.net.Uri;
import android.os.ParcelFileDescriptor;
import android.util.LruCache;
import org.json.*;
import java.io.*;
import java.util.*;
import java.security.MessageDigest;
import com.tom_roush.pdfbox.io.MemoryUsageSetting;
import com.tom_roush.pdfbox.pdmodel.*;
import com.tom_roush.pdfbox.pdmodel.common.PDRectangle;
import com.tom_roush.pdfbox.pdmodel.graphics.state.PDExtendedGraphicsState;
import com.tom_roush.pdfbox.pdmodel.interactive.annotation.PDAnnotationText;
import com.tom_roush.pdfbox.pdmodel.interactive.documentnavigation.outline.*;
import com.tom_roush.pdfbox.text.*;
import com.tom_roush.pdfbox.util.Matrix;

final class Mark {
    static final int HAND=0,HIGHLIGHT=1,PEN=2,NOTE=3,ERASE=5,TEXT=6,IMAGE=7,ADD_TEXT=8;
    final int page,type,color;
    final ArrayList<Float> pts=new ArrayList<>();
    String text="",asset="",ops="";
    float unit=.0045f;
    int nib=0;
    int paper=Color.WHITE;
    final RectF crop=new RectF(0,0,1,1);
    int family=0,style=0,originalStyle=0;
    String fontKey="",fontName="";
    float pageWidth=600;
    Typeface face(){
        String familyName=family==2?"serif":family==3?"monospace":"sans-serif";
        if(family==4){
            String name=fontName.toLowerCase(Locale.ROOT);
            if(name.contains("courier")||name.contains("mono"))familyName="monospace";
            else if(name.contains("times")||name.contains("roman")||name.contains("serif")||name.contains("georgia"))familyName="serif";
        }
        return Typeface.create(familyName,style&3);
    }
    Rect cropPixels(Bitmap b){
        int w=b.getWidth(),h=b.getHeight();
        int left=Math.min(w-1,Math.max(0,Math.round(crop.left*w))),top=Math.min(h-1,Math.max(0,Math.round(crop.top*h)));
        return new Rect(left,top,Math.min(w,Math.max(left+1,Math.round(crop.right*w))),Math.min(h,Math.max(top+1,Math.round(crop.bottom*h))));
    }
    Bitmap preview;
    boolean fetching,unavailable;
    float fitted;
    Mark copy(){
        Mark n=new Mark(page,type,color);n.pts.addAll(pts);n.unit=unit;n.nib=nib;n.asset=asset;n.ops=ops;n.paper=paper;n.preview=preview;n.text=text;
        n.crop.set(crop);n.family=family;n.style=style;n.originalStyle=originalStyle;n.fontKey=fontKey;n.fontName=fontName;n.pageWidth=pageWidth;
        return n;
    }
    float thickness(){return type==HIGHLIGHT?.032f:unit;}
    float textSize(){
        if(fitted>0)return fitted;
        if(family==4)return unit;
        Paint p=new Paint(Paint.ANTI_ALIAS_FLAG);p.setTextSize(1000);p.setTypeface(face());
        return fitted=Math.min(unit,Math.max(.01f,.99f-x(0))*1000/Math.max(1,p.measureText(text)));
    }
    Mark(int p,int kind,int c){page=p;type=kind;color=c;}
    void add(float x,float y){pts.add(x);pts.add(y);}
    float x(int i){return pts.get(i*2);}
    float y(int i){return pts.get(i*2+1);}
    int size(){return pts.size()/2;}
    String label(){return type==TEXT?"Text":type==IMAGE?"Image":type==NOTE?"Note":type==PEN?"Pen":"Highlight";}
    JSONArray save(){return new JSONArray().put(page).put(type).put(color).put(text).put(new JSONArray(pts)).put(Float.toString(unit)).put(asset).put(ops).put(paper)
            .put(new JSONArray(Arrays.asList(crop.left,crop.top,crop.right,crop.bottom))).put(family).put(style).put(originalStyle).put(fontKey).put(fontName).put(Float.toString(pageWidth)).put(nib);}
    Mark(JSONArray a)throws JSONException{
        this(a.getInt(0),a.getInt(1),a.getInt(2));text=a.getString(3);
        unit=(float)a.optDouble(5,.0045);asset=a.optString(6);ops=a.optString(7);paper=a.optInt(8,Color.WHITE);
        JSONArray area=a.optJSONArray(9);
        if(area!=null)crop.set((float)area.getDouble(0),(float)area.getDouble(1),(float)area.getDouble(2),(float)area.getDouble(3));
        family=a.optInt(10,0);style=a.optInt(11,0);originalStyle=a.optInt(12,0);fontKey=a.optString(13,"");fontName=a.optString(14,"");pageWidth=(float)a.optDouble(15,600);
        nib=Math.max(0,Math.min(7,a.optInt(16,0)));
        JSONArray v=a.getJSONArray(4);
        for(int i=0;i+1<v.length();i+=2)add((float)v.getDouble(i),(float)v.getDouble(i+1));
    }
    void draw(Canvas c,RectF rect,Paint paint){
        paint.reset();paint.setAntiAlias(true);paint.setColor(color);
        float w=rect.width(),h=rect.height();
        if(type==TEXT){
            if(size()>=3){
                paint.setColor(paper);
                c.drawRect(rect.left+x(1)*w,rect.top+y(1)*h,rect.left+x(2)*w,rect.top+y(2)*h,paint);
            }
            paint.setColor(color);paint.setTypeface(face());paint.setUnderlineText((style&4)!=0);paint.setTextSize(textSize()*w);
            c.drawText(text,rect.left+x(0)*w,rect.top+y(0)*h,paint);return;
        }
        if(type==IMAGE){
            RectF dst=new RectF(rect.left+x(0)*w,rect.top+y(0)*h,rect.left+x(1)*w,rect.top+y(1)*h);
            if(preview!=null){paint.setFilterBitmap(true);c.drawBitmap(preview,cropPixels(preview),dst,paint);}
            else{paint.setColor(0x448688aa);c.drawRect(dst,paint);}
            return;
        }
        if(type==NOTE){
            float x=rect.left+x(0)*w,y=rect.top+y(0)*h;
            c.drawCircle(x,y,w*.019f,paint);paint.setColor(0xff302347);
            c.drawRect(x-.009f*w,y-.005f*w,x+.009f*w,y-.002f*w,paint);
            c.drawRect(x-.009f*w,y+.002f*w,x+.004f*w,y+.005f*w,paint);return;
        }
        if(type==HIGHLIGHT){
            paint.setAlpha(130);
            if(android.os.Build.VERSION.SDK_INT>=29)paint.setBlendMode(BlendMode.MULTIPLY);
            else paint.setXfermode(new PorterDuffXfermode(PorterDuff.Mode.MULTIPLY));
        }
        if(type==PEN&&nib!=0){Ink.draw(this,c,rect,paint);return;}
        paint.setStrokeWidth(w*thickness());
        paint.setStrokeCap(Paint.Cap.ROUND);paint.setStyle(Paint.Style.STROKE);
        float xx=x(0)*w+rect.left,yy=y(0)*h+rect.top;
        Path path=new Path();path.moveTo(xx,yy);
        for(int i=1;i<size();i++)path.lineTo(rect.left+x(i)*w,rect.top+y(i)*h);
        if(size()==1)path.lineTo(xx+.1f,yy);
        paint.setStrokeJoin(Paint.Join.ROUND);c.drawPath(path,paint);
    }
}
final class Book {
    static final String SAMPLE="sample:atlas";
    String uri,title;final String id;
    final File file,images;
    final Context context;
    File imageFile(String leaf)throws IOException{
        if(!leaf.matches("[0-9a-f-]{36}\\.(png|jpg)"))throw new IOException("Image missing");
        return new File(images,leaf);
    }
    final PdfRenderer renderer;
    final int count;
    final float[] ratios,pageWidths;
    final ArrayList<Mark> marks=new ArrayList<>(),embedded=new ArrayList<>();
    final TreeSet<Integer> stars=new TreeSet<>();
    final SharedPreferences state;
    final LruCache<String,Bitmap> cache;
    volatile boolean closed;
    volatile int low,high;
    boolean readOnly;
    int page;
    float zoom,offset,pan;
    Book(Context c,String src,String name,int budget)throws Exception{
        context=c;uri=src;title=name;
        file=File.createTempFile("reading-",".pdf",c.getCacheDir());
        MessageDigest digest=MessageDigest.getInstance("SHA-256");
        try(InputStream input=SAMPLE.equals(src)?c.getAssets().open("Alpine Atlas.pdf"):c.getContentResolver().openInputStream(Uri.parse(src));
            OutputStream out=new BufferedOutputStream(new FileOutputStream(file))){
            if(input==null)throw new IOException("No file");
            byte[] buf=new byte[65536];int n;
            while((n=input.read(buf))!=-1){
                if(n==0)continue;digest.update(buf,0,n);out.write(buf,0,n);
            }
        }catch(Exception e){file.delete();throw e;}
        id=android.util.Base64.encodeToString(digest.digest(),11);
        images=new File(c.getFilesDir(),"images-"+id);
        ParcelFileDescriptor fd=ParcelFileDescriptor.open(file,ParcelFileDescriptor.MODE_READ_ONLY);
        try{renderer=new PdfRenderer(fd);}catch(Exception e){fd.close();file.delete();throw e;}
        count=renderer.getPageCount();
        if(count==0||count>50000){close();throw new IOException("Unsupported page count");}
        ratios=new float[count];pageWidths=new float[count];
        for(int j=0;j<Math.min(count,60);j++){
            try(PdfRenderer.Page p=renderer.openPage(j)){pageWidths[j]=p.getWidth();ratios[j]=(float)p.getHeight()/Math.max(1,p.getWidth());}
            catch(Exception e){ratios[j]=1.414f;}
        }
        cache=new LruCache<String,Bitmap>(budget){protected int sizeOf(String k,Bitmap b){return b.getByteCount();}};
        state=c.getSharedPreferences("book-"+id,0);
        page=Math.max(0,Math.min(count-1,state.getInt("page",SAMPLE.equals(src)?2:0)));
        zoom=state.getFloat("zoom",1);offset=state.getFloat("offset",0);pan=state.getFloat("pan",0);
        try{
            JSONArray arr=new JSONArray(state.getString("marks","[]"));
            for(int i=0;i<arr.length();i++){Mark m=new Mark(arr.getJSONArray(i));if(m.page<count&&m.size()>0){
                    marks.add(m);
                }}
            for(String str:state.getStringSet("stars",Collections.emptySet()))stars.add(Integer.parseInt(str));
        }catch(Exception ignored){}
    }
    void store(){
        JSONArray arr=new JSONArray();for(Mark m:marks)arr.put(m.save());
        Set<String> set=new HashSet<>();for(int i:stars)set.add(""+i);
        state.edit().putString("marks",arr.toString()).putStringSet("stars",set).apply();
    }
    void position(){state.edit().putInt("page",page).putFloat("zoom",zoom).putFloat("offset",offset).putFloat("pan",pan).apply();}
    float ratio(int j){return ratios[j]<=0?ratios[0]:ratios[j];}
    // Renderer access is serialized on the rendering worker. The UI reads only completed bitmaps.
    Bitmap render(int j,int width){
        if(closed)return null;
        try(PdfRenderer.Page p=renderer.openPage(j)){
            pageWidths[j]=p.getWidth();float ratio=(float)p.getHeight()/Math.max(1,p.getWidth());
            int w=Math.max(1,Math.min(width,(int)Math.sqrt(cache.maxSize()*.070f/ratio)));
            int h=Math.max(1,(int)(w*ratio+.5f));
            if(h>8000||w>8000){float k=8000f/Math.max(w,h);w=Math.max(1,(int)(w*k));h=Math.max(1,(int)(h*k));}
            Bitmap b=Bitmap.createBitmap(w,h,Bitmap.Config.ARGB_8888);b.eraseColor(Color.WHITE);
            p.render(b,null,null,PdfRenderer.Page.RENDER_MODE_FOR_DISPLAY);
            return b;
        }catch(OutOfMemoryError e){cache.evictAll();return null;}catch(Exception e){return null;}
    }
    void close(){closed=true;try{renderer.close();}catch(Exception ignored){}file.delete();}
    PDDocument load()throws IOException{
        return PDDocument.load(file,MemoryUsageSetting.setupMixed(12*1024*1024L).setTempDir(file.getParentFile()));
    }
    static boolean locked(PDDocument doc)throws IOException{
        return doc.isEncrypted()||!doc.getSignatureDictionaries().isEmpty()||!doc.getCurrentAccessPermission().canModify();
    }
    LinkedHashMap<String,Integer> outline(List<Mark> notes)throws IOException{
        LinkedHashMap<String,Integer> out=new LinkedHashMap<>();
        try(PDDocument doc=load()){
            readOnly=locked(doc);
            // Embedded PDF notes stay separate from local edits. Saving another copy
            // preserves the originals without writing them a second time.
            int pageIndex=0;
            for(PDPage page:doc.getPages()){
                if(closed||notes.size()>=1000)break;
                try{
                    for(com.tom_roush.pdfbox.pdmodel.interactive.annotation.PDAnnotation an:page.getAnnotations()){
                        if(!(an instanceof PDAnnotationText)||an.getContents()==null||an.getRectangle()==null)continue;
                        PDRectangle crop=page.getCropBox(),r=an.getRectangle();
                        float u=(r.getLowerLeftX()+r.getWidth()/2-crop.getLowerLeftX())/crop.getWidth();
                        float v=(r.getLowerLeftY()+r.getHeight()/2-crop.getLowerLeftY())/crop.getHeight();
                        if(!(u>=0&&u<=1&&v>=0&&v<=1))continue;
                        int noteColor=0xffffcf38;
                        if(an.getColor()!=null&&an.getColor().getComponents().length>0)try{noteColor=0xff000000|an.getColor().toRGB();}catch(Exception ignored){}
                        Mark m=new Mark(pageIndex,Mark.NOTE,noteColor);m.text=an.getContents();
                        switch(page.getRotation()){
                            case 90:m.add(v,u);break;
                            case 180:m.add(1-u,v);break;
                            case 270:m.add(1-v,1-u);break;
                            default:m.add(u,1-v);
                        }
                        notes.add(m);
                        if(notes.size()>=1000)break;
                    }
                }catch(IOException|RuntimeException ignore){}
                pageIndex++;
            }
            PDDocumentOutline root=doc.getDocumentCatalog().getDocumentOutline();
            if(root!=null){
                PDOutlineItem it=root.getFirstChild();
                for(int i=0;it!=null&&i<300;i++,it=it.getNextSibling()){
                    PDPage dest=it.findDestinationPage(doc);
                    if(dest!=null){int n=doc.getPages().indexOf(dest);if(n>=0)out.put((n+1)+"   "+it.getTitle(),n);}
                }
            }
        }return out;
    }
    LinkedHashMap<String,Integer> search(String term,List<Mark> edits)throws IOException{
        LinkedHashMap<String,Integer> found=new LinkedHashMap<>();
        try(PDDocument doc=load()){
            TextEdit.rewrite(doc,edits);
            Map<Integer,StringBuilder> typed=new HashMap<>();
            for(Mark m:edits)if(m.type==Mark.TEXT)typed.computeIfAbsent(m.page,k->new StringBuilder()).append(' ').append(m.text);
            PDFTextStripper reader=new PDFTextStripper();reader.setSortByPosition(true);
            for(int i=0;i<count&&found.size()<100&&!closed;i++){
                reader.setStartPage(i+1);reader.setEndPage(i+1);
                String t=reader.getText(doc).replaceAll("\\s+"," ").trim();
                if(typed.containsKey(i))t+=typed.get(i);
                int index=t.toLowerCase(Locale.ROOT).indexOf(term.toLowerCase(Locale.ROOT));
                if(index>=0)found.put("Page "+(i+1)+"   ·   "+t.substring(Math.min(t.length(),Math.max(0,index-28)),Math.min(t.length(),index+term.length()+46)),i);
            }
        }return found;
    }
    // A tap targets the text line nearest the pointer. Drag highlighting also works on scans.
    Mark line(int index,float x,float y,int color)throws IOException{
        try(PDDocument doc=load()){
            PDPage p=doc.getPage(index);PDRectangle box=p.getCropBox();
            if(p.getRotation()!=0)return null;
            float w=box.getWidth(),h=box.getHeight();
            final Mark[] hit={null};
            PDFTextStripper r=new PDFTextStripper(){
                @Override protected void writeString(String s,List<TextPosition> chars)throws IOException{
                    if(chars.isEmpty()||hit[0]!=null)return;
                    TextPosition a=chars.get(0),b=chars.get(chars.size()-1);
                    float l=a.getXDirAdj(),right=b.getXDirAdj()+b.getWidthDirAdj();
                    float center=a.getYDirAdj()-a.getHeightDir()*.45f;
                    if(x*w>=l-4&&x*w<=right+4&&Math.abs(y*h-center)<Math.max(6,a.getHeightDir()*.9f)){
                        Mark m=new Mark(index,Mark.HIGHLIGHT,color);
                        m.text=s.trim();m.add(l/w,center/h);m.add(right/w,center/h);hit[0]=m;
                    }
                }
            };
            r.setSortByPosition(true);r.setStartPage(index+1);r.setEndPage(index+1);r.getText(doc);
            return hit[0];
        }
    }
    void export(File output,List<Mark> edits)throws IOException{
        try(PDDocument doc=load()){
            if(locked(doc))throw new IOException("Read only");
            TextEdit.Writer extra=new TextEdit.Writer(this,doc,edits);
            TextEdit.rewrite(doc,edits);
            for(Mark m:edits){
                PDPage page=doc.getPage(m.page);PDRectangle box=page.getCropBox();
                float x=box.getLowerLeftX(),y=box.getLowerLeftY(),w=box.getWidth(),h=box.getHeight();
                int rot=page.getRotation();boolean swap=rot==90||rot==270;
                float width=swap?h:w,height=swap?w:h;
                Matrix transform=rot==90?new Matrix(0,1,1,0,x,y):rot==180?new Matrix(-1,0,0,1,x+w,y):
                    rot==270?new Matrix(0,-1,-1,0,x+w,y+h):new Matrix(1,0,0,-1,x,y+h);
                if(m.type==Mark.NOTE){
                    PointF pos=transform.transformPoint(m.x(0)*width,m.y(0)*height);
                    PDAnnotationText note=new PDAnnotationText();note.setContents(m.text);note.setName("Comment");
                    note.setColor(new com.tom_roush.pdfbox.pdmodel.graphics.color.PDColor(new float[]{Color.red(m.color)/255f,Color.green(m.color)/255f,Color.blue(m.color)/255f},com.tom_roush.pdfbox.pdmodel.graphics.color.PDDeviceRGB.INSTANCE));
                    note.setRectangle(new PDRectangle(pos.x-9,pos.y-9,18,18));note.setPrinted(true);
                    page.getAnnotations().add(note);continue;
                }
                try(PDPageContentStream stream=new PDPageContentStream(doc,page,PDPageContentStream.AppendMode.APPEND,true,true)){
                    stream.saveGraphicsState();stream.transform(transform);
                    if(m.type==Mark.TEXT||m.type==Mark.IMAGE){
                        extra.draw(stream,m,width,height);stream.restoreGraphicsState();continue;
                    }
                    if(m.type==Mark.PEN&&m.nib!=0){Ink.export(m,stream,width,height);stream.restoreGraphicsState();continue;}
                    stream.setStrokingColor(Color.red(m.color)/255f,Color.green(m.color)/255f,Color.blue(m.color)/255f);
                    stream.setLineJoinStyle(1);stream.setLineCapStyle(1);
                    stream.setLineWidth(width*m.thickness());
                    if(m.type==Mark.HIGHLIGHT){
                        PDExtendedGraphicsState gs=new PDExtendedGraphicsState();gs.setStrokingAlphaConstant(.51f);gs.setBlendMode(com.tom_roush.pdfbox.pdmodel.graphics.blend.BlendMode.MULTIPLY);
                        stream.setGraphicsStateParameters(gs);
                    }
                    stream.moveTo(m.x(0)*width,m.y(0)*height);
                    for(int i=1;i<m.size();i++)stream.lineTo(m.x(i)*width,m.y(i)*height);
                    if(m.size()==1)stream.lineTo(m.x(0)*width+.01f,m.y(0)*height);
                    stream.stroke();stream.restoreGraphicsState();
                }
            }
            doc.save(output);
        }
    }
}
