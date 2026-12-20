package com.lumenpdf.reader;

import android.graphics.*;
import android.view.*;
import android.widget.*;

// Coordinates stay in the original photo. Cropping, undo and re-cropping never resample the source.
final class CropView extends View {
    final MainActivity a;
    final Bitmap image;
    final RectF source=new RectF(),box=new RectF(),initial=new RectF();
    final RectF crop;
    final Paint p=new Paint(3);
    int sides;
    float downX,downY;
    final TextView info;
    CropView(MainActivity a,Mark m,TextView info){
        super(a);this.a=a;image=m.preview;this.info=info;crop=new RectF(m.crop);
        setContentDescription("Crop photo. Drag corners or edges to resize and drag inside to move.");
        setBackground(a.shape(0xff10101a,17));update();
    }
    void update(){
        info.setText("Width "+Math.round(crop.width()*100)+"%     Height "+Math.round(crop.height()*100)+"%");
        invalidate();
    }
    void reset(){crop.set(0,0,1,1);update();}
    protected void onSizeChanged(int w,int h,int ow,int oh){
        int pad=a.dp(17);
        float s=Math.min((w-2f*pad)/image.getWidth(),(h-2f*pad)/image.getHeight());
        float dx=s*image.getWidth()/2,dy=s*image.getHeight()/2;
        source.set(w*.5f-dx,h*.5f-dy,w*.5f+dx,h*.5f+dy);
    }
    protected void onDraw(Canvas c){
        box.set(source.left+crop.left*source.width(),source.top+crop.top*source.height(),
                source.left+crop.right*source.width(),source.top+crop.bottom*source.height());
        p.reset();p.setFlags(3);c.drawBitmap(image,null,source,p);
        c.save();c.clipOutRect(box);c.drawColor(0x99070117);c.restore();
        p.setStyle(Paint.Style.STROKE);p.setStrokeWidth(a.dp(1));p.setColor(0xeeffffff);c.drawRect(box,p);
        for(int i=1;i<=2;i++){
            float x=box.left+box.width()*i/3f,y=box.top+box.height()*i/3f;
            p.setColor(0xb0ffffff);p.setStrokeWidth(Math.max(1,a.density*.7f));
            c.drawLine(x,box.top,x,box.bottom,p);c.drawLine(box.left,y,box.right,y,p);
        }
        p.setColor(0xffbdabff);p.setStrokeWidth(a.dp(1));
        if(sides!=0){
            if(Math.abs(box.centerX()-source.centerX())<1)c.drawLine(box.centerX(),source.top,box.centerX(),source.bottom,p);
            if(Math.abs(box.centerY()-source.centerY())<1)c.drawLine(source.left,box.centerY(),source.right,box.centerY(),p);
        }
        p.setStrokeCap(Paint.Cap.ROUND);
        for(int dir:new int[]{-1,1})for(int up:new int[]{-1,1}){
            float x=dir<0?box.left:box.right,y=up<0?box.top:box.bottom;
            for(int layer=0;layer<2;layer++){
                p.setStrokeWidth(a.dp(layer==0?5:3));p.setColor(layer==0?0x66000000:Color.WHITE);
                c.drawLine(x,y,x-dir*Math.min(box.width()/3,a.dp(18)),y,p);
                c.drawLine(x,y,x,y-up*Math.min(box.height()/3,a.dp(18)),p);
            }
        }
        p.setColor(Color.WHITE);p.setStrokeWidth(a.dp(3));
        if(box.width()>a.dp(70))for(float y:new float[]{box.top,box.bottom})c.drawLine(box.centerX()-a.dp(8),y,box.centerX()+a.dp(8),y,p);
        if(box.height()>a.dp(70))for(float x:new float[]{box.left,box.right})c.drawLine(x,box.centerY()-a.dp(8),x,box.centerY()+a.dp(8),p);
    }
    float clamp(float x,float lo,float hi){return Math.max(lo,Math.min(hi,x));}
    public boolean onTouchEvent(MotionEvent e){
        int event=e.getActionMasked();
        float x=e.getX(),y=e.getY();
        if(event==MotionEvent.ACTION_DOWN){
            initial.set(crop);downX=x;downY=y;sides=0;
            float slop=a.dp(21);
            if(x<box.left-slop||x>box.right+slop||y<box.top-slop||y>box.bottom+slop)return false;
            if(Math.abs(x-box.left)<Math.min(slop,box.width()*.34f))sides|=1;
            else if(Math.abs(x-box.right)<Math.min(slop,box.width()*.34f))sides|=2;
            if(Math.abs(y-box.top)<Math.min(slop,box.height()*.34f))sides|=4;
            else if(Math.abs(y-box.bottom)<Math.min(slop,box.height()*.34f))sides|=8;
            if(sides==0)sides=16;
            getParent().requestDisallowInterceptTouchEvent(true);invalidate();return true;
        }
        if(event==MotionEvent.ACTION_UP||event==MotionEvent.ACTION_CANCEL){
            if(event==MotionEvent.ACTION_CANCEL)crop.set(initial);
            sides=0;getParent().requestDisallowInterceptTouchEvent(false);update();return true;
        }
        float dx=(x-downX)/source.width(),dy=(y-downY)/source.height();
        float minW=Math.min(.5f,Math.max(.05f,a.dp(32)/source.width()));
        float minH=Math.min(.5f,Math.max(.05f,a.dp(32)/source.height()));
        crop.set(initial);
        if(sides==16){
            float midX=initial.centerX()+dx,midY=initial.centerY()+dy;
            if(Math.abs(midX-.5f)*source.width()<a.dp(5))dx=.5f-initial.centerX();
            if(Math.abs(midY-.5f)*source.height()<a.dp(5))dy=.5f-initial.centerY();
            crop.offset(clamp(dx,-initial.left,1-initial.right),clamp(dy,-initial.top,1-initial.bottom));
        }else{
            if((sides&1)!=0)crop.left=clamp(initial.left+dx,0,initial.right-minW);
            if((sides&2)!=0)crop.right=clamp(initial.right+dx,initial.left+minW,1);
            if((sides&4)!=0)crop.top=clamp(initial.top+dy,0,initial.bottom-minH);
            if((sides&8)!=0)crop.bottom=clamp(initial.bottom+dy,initial.top+minH,1);
        }
        update();return true;
    }
}
