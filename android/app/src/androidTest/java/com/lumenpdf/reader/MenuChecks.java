package com.lumenpdf.reader;
import android.app.*;
import android.content.*;
import android.graphics.*;
import android.os.*;
import android.view.*;
import java.io.*;
import java.util.*;
public class MenuChecks extends Instrumentation {
 MainActivity a;StringBuilder result=new StringBuilder();String layout;
 void check(boolean b,String msg){if(!b)throw new AssertionError(msg);result.append("PASS ").append(msg).append("\n");}
 void ui(Runnable r){runOnMainSync(r);waitForIdleSync();}
 void drawSelected(int style){
  PageCanvas page=a.pages;page.jump(a.book.page);
  float beforeY=page.y,x=page.left+page.width*.35f,y=a.topInset()+a.dp(40);
  int before=a.book.marks.size();long down=SystemClock.uptimeMillis();
  for(int i=0;i<12;i++){
   int action=i==0?MotionEvent.ACTION_DOWN:i==11?MotionEvent.ACTION_UP:MotionEvent.ACTION_MOVE;
   MotionEvent event=MotionEvent.obtain(down,down+i*16,action,x+i*a.dp(4),y+i*a.dp(1),0);
   page.dispatchTouchEvent(event);event.recycle();
  }
  try{
   check(a.book.marks.size()==before+1,"touch drag creates stroke "+style);
   Mark added=a.book.marks.get(before);
   check(added.type==Mark.PEN&&added.nib==style&&added.size()>2,"touch stroke keeps preset "+style);
   check(page.y==beforeY,"drawing keeps page in place "+style);
  }finally{a.editor.undo();}
  check(a.book.marks.size()==before,"undo removes touch stroke "+style);
 }
 View named(View v,String name){
  if(name.contentEquals(v.getContentDescription()==null?"":v.getContentDescription()))return v;
  if(v instanceof android.view.ViewGroup){android.view.ViewGroup g=(android.view.ViewGroup)v;for(int i=0;i<g.getChildCount();i++){View found=named(g.getChildAt(i),name);if(found!=null)return found;}}
  return null;
 }
 public void onCreate(Bundle args){super.onCreate(args);layout=args==null?"phone":args.getString("layout","phone");start();}
 void visible(Glass g){
  check(g!=null&&g.getWidth()>0,"tile laid out");
  check(g.getBottom()<=a.center.getHeight()-a.dp(80),"tile clears bottom dock");
  check(g.getLeft()>=0&&g.getRight()<=a.center.getWidth()&&g.getBottom()<=a.center.getHeight(),"tile inside "+layout);
 }
 @Override public void onStart(){
  Bundle out=new Bundle();
  try{
   a=(MainActivity)startActivitySync(new Intent(getTargetContext(),MainActivity.class).addFlags(Intent.FLAG_ACTIVITY_NEW_TASK));
   ui(()->a.open(Book.SAMPLE));
   for(int i=0;i<100;i++){Thread.sleep(100);if(a.book!=null&&a.pages!=null&&!a.checking)break;}
   Thread.sleep(900);
   ui(()->{check(a.book!=null,"sample opens");a.quiet=false;a.left=layout.contains("left");a.tool=a.lastTool=Mark.PEN;a.updateTools(false);});
   Thread.sleep(150);
   ui(()->a.annotationMenus.toggle());Thread.sleep(500);
   ui(()->{visible(a.annotationMenus.menu);a.annotationMenus.presets(true);});Thread.sleep(500);
   ui(()->{visible(a.annotationMenus.variants);check(a.annotationMenus.menu.getRight()<=a.annotationMenus.variants.getLeft()||a.annotationMenus.variants.getRight()<=a.annotationMenus.menu.getLeft(),"menus do not overlap");});
   getUiAutomation().takeScreenshot().compress(Bitmap.CompressFormat.PNG,100,new FileOutputStream(new File(a.getExternalFilesDir(null),"menus-"+layout+".png")));
   ui(()->{check(a.annotationMenus.back()&&a.annotationMenus.variants==null&&a.annotationMenus.menu!=null,"back dismisses third tile");check(a.annotationMenus.back()&&a.annotationMenus.menu==null,"back dismisses second tile");});
   ui(()->{check(named(a.tools,"Highlight")==null&&named(a.tools,"Eraser")==null&&named(a.tools,"Annotate")!=null,"tools grouped under annotate");});
   for(int n=0;n<8;n++){
    final int style=n;
    ui(()->{a.annotationMenus.toggle();a.annotationMenus.presets(style>=4);View choice=named(a.annotationMenus.variants,Ink.NAMES[style]+(a.nib==style?" ✓":""));check(choice!=null&&choice.performClick(),"style choice clickable "+style);check(a.nib==style&&a.tool==Mark.PEN&&a.annotationMenus.menu==null,"choice enters drawing "+style);drawSelected(style);});
   }
   ArrayList<Mark> marks=new ArrayList<>();
   for(int n=0;n<8;n++){
    Mark m=new Mark(0,Mark.PEN,0xff7146ab);m.nib=n;m.unit=.013f;
    for(int k=0;k<32;k++)m.add(.12f+k*.022f,.15f+n*.08f+.02f*(float)Math.sin(k*.3));
    Mark loaded=new Mark(m.save());check(loaded.nib==n&&loaded.size()==32&&loaded.copy().nib==n,"style roundtrip "+n);marks.add(loaded);
   }
   Mark old=new Mark(new org.json.JSONArray("[0,2,-16777216,\"\",[0.1,0.1,0.4,0.4]]"));check(old.nib==0,"legacy pen loads as monoline");
   Bitmap strokes=Bitmap.createBitmap(700,1000,Bitmap.Config.ARGB_8888);Canvas canvas=new Canvas(strokes);canvas.drawColor(Color.WHITE);
   for(Mark m:marks)m.draw(canvas,new RectF(0,0,700,1000),new Paint(3));
   strokes.compress(Bitmap.CompressFormat.PNG,100,new FileOutputStream(new File(a.getExternalFilesDir(null),"strokes.png")));
   File pdf=new File(a.getExternalFilesDir(null),"brush-export.pdf");a.book.export(pdf,marks);check(pdf.length()>1000,"eight styles export");
   android.graphics.pdf.PdfRenderer renderer=new android.graphics.pdf.PdfRenderer(ParcelFileDescriptor.open(pdf,ParcelFileDescriptor.MODE_READ_ONLY));
   check(renderer.getPageCount()==8,"export retains eight pages");
   android.graphics.pdf.PdfRenderer.Page first=renderer.openPage(0);Bitmap raster=Bitmap.createBitmap(700,1000,Bitmap.Config.ARGB_8888);first.render(raster,null,null,android.graphics.pdf.PdfRenderer.Page.RENDER_MODE_FOR_DISPLAY);first.close();renderer.close();
   raster.compress(Bitmap.CompressFormat.PNG,100,new FileOutputStream(new File(a.getExternalFilesDir(null),"export-render.png")));
   int ink=0;for(int y=0;y<1000;y++)for(int x=0;x<700;x++){int c=raster.getPixel(x,y);if(Color.red(c)>70&&Color.red(c)<150&&Color.blue(c)>120&&Color.green(c)<100)ink++;}check(ink>1000,"Android PDF renderer sees exported ink");
   for(Mark m:marks)check(Editor.touches(m,m.x(10),m.y(10),1.42f,.02f),"eraser hits style "+m.nib);
   ui(()->{ArrayList<Mark> original=new ArrayList<>(a.book.marks);a.editor.checkpoint();a.book.marks.add(marks.get(7));a.editor.undo();check(a.book.marks.equals(original),"undo restores original edits");a.book.marks.add(marks.get(6));a.editor.erase(0,marks.get(6).x(10),marks.get(6).y(10));a.editor.finishErase(true);check(a.book.marks.contains(marks.get(6)),"cancelled eraser restores brush");a.book.marks.clear();a.book.marks.addAll(original);a.saveMarks();});
   ui(()->{a.annotationMenus.toggle();a.annotationMenus.presets(false);a.collapseTools();});
   Thread.sleep(500);
   ui(()->{check(a.annotationMenus.menu==null&&a.annotationMenus.variants==null,"collapse clears children");a.quiet=true;a.tool=Mark.PEN;a.updateTools(false);a.annotationMenus.toggle();});
   Thread.sleep(200);ui(()->check(a.annotationMenus.menu.getAlpha()==1,"reduced motion opens immediately"));
   out.putString("stream",result.toString());finish(Activity.RESULT_OK,out);
  }catch(Throwable t){out.putString("stream",result+"FAIL "+android.util.Log.getStackTraceString(t));finish(Activity.RESULT_CANCELED,out);}
 }
}
