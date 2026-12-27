package com.lumenpdf.reader;

import android.view.*;
import android.widget.OverScroller;
import android.graphics.*;
import android.animation.*;
import java.util.*;

final class PageCanvas extends View {
    final MainActivity a;final Book book;
    final GestureDetector gesture;final ScaleGestureDetector pinch;final OverScroller scroller;
    final ArrayList<Glass> glasses=new ArrayList<>();
    final Paint paint=new Paint(3),ink=new Paint(3);
    final float[] top;
    final RectF rect=new RectF();
    float width,base,left,y,total,pan,lastX,lastY;
    int first,last,revision;
    Mark removeTarget;final Paint overlay=new Paint(3);
    Mark active;
    boolean imagesSynced,twoFingers;
    ValueAnimator change;
    PageCanvas(MainActivity a,Book book){
        super(a);this.a=a;this.book=book;top=new float[book.count+1];scroller=new OverScroller(a);
        setContentDescription(book.title+". Scroll with two fingers when drawing.");setFocusable(true);
        gesture=new GestureDetector(a,new GestureDetector.SimpleOnGestureListener(){
            public boolean onDown(MotionEvent e){scroller.forceFinished(true);return true;}
            public boolean onScroll(MotionEvent one,MotionEvent two,float dx,float dy){
                if(!pinch.isInProgress()){y+=dy;pan+=dx;place();}return true;
            }
            public boolean onSingleTapConfirmed(MotionEvent e){if(!twoFingers&&thisViewActive()){
                    int n=pageAt(y+e.getY());
                    if(!a.inFocus){
                        for(Mark m:book.embedded)if(near(m,n,e)){a.showNote(m);return true;}
                        for(Mark m:book.marks)if(near(m,n,e)){a.showNote(m);return true;}
                    }
                    a.focus();
                }
                return true;}
            public boolean onDoubleTap(MotionEvent e){zoomTo(book.zoom>1.05f?1f:1.75f,e.getX(),e.getY());return true;}
            public boolean onFling(MotionEvent one,MotionEvent two,float vx,float vy){
                if(!a.reduced()&&!twoFingers){scroller.fling((int)pan,(int)y,(int)-vx,(int)-vy,-(int)side(),(int)side(),0,(int)end());postInvalidateOnAnimation();}
                return true;
            }
        });
        pinch=new ScaleGestureDetector(a,new ScaleGestureDetector.SimpleOnScaleGestureListener(){
            public boolean onScaleBegin(ScaleGestureDetector g){lastX=g.getFocusX();lastY=g.getFocusY();return true;}
            public boolean onScale(ScaleGestureDetector g){
                float x=g.getFocusX(),v=g.getFocusY();
                y+=lastY-v;pan+=lastX-x;lastX=x;lastY=v;scale(book.zoom*g.getScaleFactor(),x,v);return true;
            }
        });
    }
    boolean thisViewActive(){return a.pages==this&&!book.closed;}
    boolean near(Mark m,int page,MotionEvent e){
        return m.type==Mark.NOTE&&m.page==page&&Math.hypot(e.getX()-left-m.x(0)*width,e.getY()+y-top[page]-m.y(0)*width*book.ratio(page))<a.dp(19);
    }
    float side(){return Math.max(0,(width-getWidth())/2);}
    float end(){return Math.max(0,total-getHeight());}
    void layoutPages(){
        base=Math.max(100,getWidth()-a.pageDp(14));
        if(a.wide())base=Math.min(base,Math.min(a.pageDp(670),Math.max(a.pageDp(310),(getHeight()-a.pageDp(72))*.78f)));
        width=base*book.zoom;
        top[0]=a.topInset()+a.dp(12);
        for(int i=0;i<book.count;i++)top[i+1]=top[i]+width*book.ratio(i)+a.dp(16);
        total=top[book.count]+a.dp(99);
    }
    @Override protected void onSizeChanged(int w,int h,int ow,int oh){
        if(w<1||h<1)return;
        scroller.forceFinished(true);
        layoutPages();y=top[book.page]-top[0]+book.offset*width;pan=book.pan*width;place();
    }
    void stopMotion(){if(change!=null)change.cancel();scroller.forceFinished(true);}
    void jump(int p){
        if(p<0||p>=book.count)return;
        if(change!=null)change.cancel();scroller.forceFinished(true);
        y=top[p]-top[0];pan=0;place();
    }
    void refresh(){
        revision++;invalidate();for(Glass g:glasses)g.invalidate();
    }
    int pageAt(float v){
        int i=Arrays.binarySearch(top,v);
        return Math.max(0,Math.min(book.count-1,i<0?-i-2:i));
    }
    void place(){
        if(width<=0||!thisViewActive())return;
        y=Math.max(0,Math.min(y,end()));pan=Math.max(-side(),Math.min(pan,side()));left=(getWidth()-width)/2-pan;
        int oldFirst=first,oldLast=last;
        first=pageAt(y);last=pageAt(y+getHeight());book.low=first;book.high=last;
        if(!imagesSynced||oldFirst!=first||oldLast!=last){imagesSynced=true;a.editor.syncImages();}
        int p=pageAt(y+a.topInset()+Math.min((getHeight()-a.topInset())*.31f,width*.6f));
        if(end()>0&&y>=end()-1)p=book.count-1;
        boolean changed=book.page!=p;
        book.page=p;book.offset=(y-top[p]+top[0])/width;book.pan=pan/width;
        a.positionChanged(changed);refresh();
    }
    void zoomTo(float value,float px,float py){
        if(change!=null)change.cancel();scroller.forceFinished(true);
        if(a.reduced()){scale(value,px,py);return;}
        change=ValueAnimator.ofFloat(book.zoom,value);change.setDuration(180);
        change.addUpdateListener(v->scale((float)v.getAnimatedValue(),px,py));change.start();
    }
    void scale(float factor,float px,float py){
        if(width<=0)return;
        int index=pageAt(y+py);
        float ry=(y+py-top[index])/width,rx=(px-left)/width;
        book.zoom=Math.max(.6f,Math.min(4f,factor));layoutPages();
        y=top[index]+ry*width-py;pan=rx*width-px+(getWidth()-width)*.5f;place();
    }
    void changedRatio(int p,float r){
        if(book.ratios[p]!=0||r<=0)return;
        book.ratios[p]=r;
        float dy=width*(r-book.ratios[0]);
        if(p<book.page)y+=dy;
        layoutPages();place();
    }
    @Override public void computeScroll(){
        if(scroller.computeScrollOffset()){pan=scroller.getCurrX();y=scroller.getCurrY();place();postInvalidateOnAnimation();}
    }
    void drawScene(Canvas c,boolean request){
        if(width<=0||book.closed)return;
        c.drawColor(a.canvasColor);
        for(int i=first;i<=last;i++){
            float t=top[i]-y;
            rect.set(left,t,left+width,t+width*book.ratio(i));
            if(c.quickReject(rect,Canvas.EdgeType.AA))continue;
            paint.setColor(Color.WHITE);c.drawRect(rect,paint);
            Bitmap b=book.cache.get("page"+i);
            if(request&&(b==null||(!pinch.isInProgress()&&(change==null||!change.isRunning())&&b.getWidth()<width*.83f)))
                a.requestPage(i,Math.round(width));
            if(b!=null)c.drawBitmap(b,null,rect,paint);
            else if(request){paint.setTextSize(a.dp(13));paint.setTextAlign(Paint.Align.CENTER);paint.setColor(0xff656477);
                c.drawText(a.failed.contains(i)?"Unable to render page "+(i+1):"Page "+(i+1),rect.centerX(),Math.max(t+a.dp(42),a.dp(42)),paint);}
            c.save();c.clipRect(rect);
            for(Mark m:book.embedded)if(m.page==i)m.draw(c,rect,ink);
            for(Mark m:book.marks)if(m.page==i)m.draw(c,rect,ink);
            if(active!=null&&active.page==i&&active.type<=Mark.PEN)active.draw(c,rect,ink);
            c.restore();
        }
    }
    float crossX(Mark m){return left+m.x(1)*width;}
    float crossY(Mark m){return top[m.page]-y+m.y(0)*width*book.ratio(m.page);}
    protected void onDraw(Canvas c){
        drawScene(c,true);
        if(a.tool==Mark.IMAGE&&!a.inFocus){
            for(Mark m:book.marks)if(m.type==Mark.IMAGE&&m.page>=first&&m.page<=last){
                float x=crossX(m),v=crossY(m);
                overlay.setStyle(Paint.Style.FILL);overlay.setColor(0xff322a49);c.drawCircle(x,v,a.dp(12),overlay);
                overlay.setStyle(Paint.Style.STROKE);overlay.setStrokeWidth(a.dp(1));overlay.setColor(Color.WHITE);c.drawCircle(x,v,a.dp(12),overlay);
                overlay.setStrokeWidth(a.dp(2));overlay.setStrokeCap(Paint.Cap.ROUND);
                float d=a.dp(4);c.drawLine(x-d,v-d,x+d,v+d,overlay);c.drawLine(x+d,v-d,x-d,v+d,overlay);
            }
        }
        if(active!=null&&active.type==Mark.ERASE){
            float x=left+active.x(0)*width,v=top[active.page]-y+active.y(0)*width*book.ratio(active.page),r=a.pageDp(a.eraser*.5f);
            overlay.setStyle(Paint.Style.FILL);overlay.setColor(0x557f63ee);c.drawCircle(x,v,r,overlay);
            overlay.setStyle(Paint.Style.STROKE);overlay.setColor(Color.WHITE);overlay.setStrokeWidth(a.dp(3));c.drawCircle(x,v,r,overlay);
            overlay.setColor(0xff453377);overlay.setStrokeWidth(a.dp(1));c.drawCircle(x,v,r,overlay);
        }
    }
    @Override public boolean onTouchEvent(MotionEvent e){
        int action=e.getActionMasked();
        if(action==MotionEvent.ACTION_DOWN){
            if(a.palette!=null){a.removeGlass(a.palette);a.palette=null;return true;}
            if(change!=null)change.cancel();scroller.forceFinished(true);twoFingers=false;
        }
        if(action==MotionEvent.ACTION_DOWN&&a.tool==Mark.IMAGE){
            for(int i=book.marks.size()-1;i>=0;i--){
                Mark m=book.marks.get(i);
                if(m.type==Mark.IMAGE&&Math.hypot(crossX(m)-e.getX(),crossY(m)-e.getY())<a.dp(20)){
                    removeTarget=m;return true;
                }
            }
        }
        if(removeTarget!=null){
            if(action==MotionEvent.ACTION_UP&&Math.hypot(crossX(removeTarget)-e.getX(),crossY(removeTarget)-e.getY())<a.dp(22))a.editor.removePhoto(removeTarget);
            if(action==MotionEvent.ACTION_UP||action==MotionEvent.ACTION_CANCEL||e.getPointerCount()>1)removeTarget=null;
            return true;
        }
        if(e.getPointerCount()>1){
            if(!twoFingers&&a.tool!=0&&a.tool!=4){
                MotionEvent start=MotionEvent.obtain(e.getDownTime(),e.getEventTime(),MotionEvent.ACTION_DOWN,e.getX(),e.getY(),0);
                gesture.onTouchEvent(start);start.recycle();
            }
            a.editor.finishErase(true);twoFingers=true;active=null;refresh();
        }
        pinch.onTouchEvent(e);
        if(a.tool==0||a.tool==4||a.inFocus||twoFingers){
            if(!pinch.isInProgress())gesture.onTouchEvent(e);
            if(action==MotionEvent.ACTION_UP||action==MotionEvent.ACTION_CANCEL)refresh();
            return true;
        }
        if(action==MotionEvent.ACTION_DOWN){
            int p=pageAt(y+e.getY());
            float rx=(e.getX()-left)/width,ry=(y+e.getY()-top[p])/(width*book.ratio(p));
            if(rx<0||ry<0||rx>1||ry>1)return true;
            if(a.checking||book.readOnly){a.toast("Document busy or read only");return true;}
            active=new Mark(p,a.tool,a.inkColor());active.add(rx,ry);
            if(a.tool==Mark.PEN){active.unit=a.penSize/667f;active.nib=a.nib;}
            if(a.tool==Mark.ERASE)a.editor.erase(p,rx,ry);
            refresh();return true;
        }
        if(active==null)return true;
        if(action==MotionEvent.ACTION_CANCEL){a.editor.finishErase(true);active=null;refresh();return true;}
        if(action==MotionEvent.ACTION_MOVE||action==MotionEvent.ACTION_UP){
            int p=active.page;float h=width*book.ratio(p);
            float x=Math.max(0,Math.min(1,(e.getX()-left)/width)),v=Math.max(0,Math.min(1,(y+e.getY()-top[p])/h));
            if(active.type==Mark.ERASE){
                int steps=Math.min(96,Math.max(1,(int)Math.ceil(Math.hypot((x-active.x(0))*width,(v-active.y(0))*h)/Math.max(1,a.pageDp(a.eraser*.38f)))));
                for(int j=1;j<=steps;j++)a.editor.erase(p,active.x(0)+(x-active.x(0))*j/steps,active.y(0)+(v-active.y(0))*j/steps);
                active.pts.set(0,x);active.pts.set(1,v);invalidate();
                if(action==MotionEvent.ACTION_UP){active=null;invalidate();a.editor.finishErase(false);}return true;
            }
            if(active.type==Mark.TEXT||active.type==Mark.ADD_TEXT||active.type==Mark.IMAGE){
                if(action==MotionEvent.ACTION_UP){Mark m=active;active=null;a.editor.tap(m);}
                return true;
            }
            int k=active.size()-1;
            if(Math.hypot((x-active.x(k))*width,(v-active.y(k))*h)>a.dp(1)){
                if(active.type==Mark.HIGHLIGHT&&Math.abs(v-active.y(0))*h<a.dp(9))v=active.y(0);
                active.add(x,v);
            }
            if(action==MotionEvent.ACTION_UP){
                Mark m=active;active=null;
                if(m.type==Mark.HIGHLIGHT&&Math.abs(m.x(0)-x)*width<a.dp(6)&&Math.abs(m.y(0)-v)*h<a.dp(6))a.line(m);
                else a.addMark(m);
            }
            refresh();
        }return true;
    }
}

