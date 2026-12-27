package com.lumenpdf.reader;

import android.animation.*;
import android.graphics.*;
import android.view.*;
import android.view.animation.*;
import android.widget.*;
import java.io.*;

// Captures only the small part of the app behind a floating control.
final class Glass extends FrameLayout {
    final MainActivity a;
    final PageCanvas pages;
    final Paint paint=new Paint(3);
    final RectF rim=new RectF();
    final Path clip=new Path();
    final boolean handle;
    int cols,rows;
    Bitmap sample;
    Canvas surface;
    float[] mesh;
    Shader border;
    final RectF middle=new RectF();
    Lens shader;
    float tx,ty,pressure,rad;
    float rollout=1f;
    boolean header,compact,dirty=true;
    ScrollView library;
    ValueAnimator press;
    int sampled=-1;
    Glass(MainActivity a,PageCanvas p,boolean arrow){
        super(a);this.a=a;pages=p;handle=arrow;
        setWillNotDraw(false);
        if(!arrow){
            setClickable(true);
            setElevation(a.full()?0f:a.dp(6));
            setOutlineProvider(new ViewOutlineProvider(){
                public void getOutline(View view,Outline out){
                    out.setRoundRect(0,0,getWidth(),getHeight(),rad);out.setAlpha(.48f);
                }
            });
        }
        if(p!=null)p.glasses.add(this);
    }
    static final class Lens {
        static String program;
        final RuntimeShader shader;
        final BitmapShader backdrop;
        Lens(Glass g)throws IOException{
            if(program==null)try(BufferedReader reader=new BufferedReader(new InputStreamReader(g.a.getAssets().open("lens.agsl")))){
                StringBuilder code=new StringBuilder();String line;
                while((line=reader.readLine())!=null)code.append(line).append('\n');
                program=code.toString();
            }
            shader=new RuntimeShader(program);
            backdrop=new BitmapShader(g.sample,Shader.TileMode.CLAMP,Shader.TileMode.CLAMP);
            backdrop.setFilterMode(BitmapShader.FILTER_MODE_LINEAR);
            shader.setFloatUniform("size",g.getWidth(),g.getHeight());
            shader.setFloatUniform("ratio",(float)g.sample.getWidth()/g.getWidth(),(float)g.sample.getHeight()/g.getHeight());
            shader.setFloatUniform("density",g.a.density);
            shader.setFloatUniform("radius",g.rad);

        }
        void apply(Glass g){
            shader.setInputShader("scene",backdrop);
            shader.setFloatUniform("touch",g.tx,g.ty);
            shader.setFloatUniform("pressure",g.pressure);
            g.paint.setShader(shader);
        }
    }
    static float bevel(float t){
        float q=Math.max(0,Math.min(1,1-t));return 1-(float)Math.sqrt(1-q*q);
    }
    protected void onSizeChanged(int w,int h,int oldW,int oldH){
        super.onSizeChanged(w,h,oldW,oldH);
        if(handle||w==0||h==0)return;
        rad=Math.min(Math.min(w,h)*.5f,a.dp(compact?26:36));
        invalidateOutline();
        rim.set(.5f,.5f,w-.5f,h-.5f);clip.reset();clip.addRoundRect(rim,rad,rad,Path.Direction.CW);
        middle.set(rim);float inset=Math.min(a.dp(13),rad*.58f);middle.inset(inset,inset);
        border=new LinearGradient(0,0,w,h,new int[]{0x88434343,0x33ffffff,0x60323232},null,Shader.TileMode.CLAMP);
        if(!a.full())return;
        sample=Bitmap.createBitmap(Math.max(2,w/3),Math.max(2,h/3),Bitmap.Config.ARGB_8888);
        surface=new Canvas(sample);dirty=true;shader=null;
        if(android.os.Build.VERSION.SDK_INT>=33)try{shader=new Lens(this);}
        catch(Exception|LinkageError ex){android.util.Log.w("LumenGlass","Using mesh",ex);}
        cols=Math.max(12,w/a.dp(3));rows=Math.max(12,h/a.dp(3));
        mesh=new float[2*(cols+1)*(rows+1)];
        int k=0;
        for(int j=0;j<=rows;j++)for(int i=0;i<=cols;i++){
            float x=(float)i*w/cols,y=(float)j*h/rows,dx=x-w/2f,dy=y-h/2f;
            float ax=Math.signum(dx)*Math.max(0,Math.abs(dx)-w/2f+rad);
            float ay=Math.signum(dy)*Math.max(0,Math.abs(dy)-h/2f+rad);
            float len=(float)Math.hypot(ax,ay),d=Math.max(0,rad-len);
            float shift=rad*(.53f*bevel(d/(rad*.62f))-.17f*bevel(d/a.dp(3)))/Math.max(1,len);
            mesh[k++]=x+ax*shift;mesh[k++]=y+ay*shift;
        }
    }
    void updateSample(){
        if(!dirty&&(pages==null||sampled==pages.revision))return;
        dirty=false;sample.eraseColor(a.bg);
        surface.save();surface.scale((float)sample.getWidth()/getWidth(),(float)sample.getHeight()/getHeight());
        if(pages!=null){
            surface.translate(-getLeft(),-getTop());pages.drawScene(surface,false);sampled=pages.revision;
        }else if(library!=null&&library.getChildCount()>0){
            View list=library.getChildAt(0);
            surface.translate(library.getLeft()-getLeft(),library.getTop()-getTop()+list.getTop()-library.getScrollY());
            list.draw(surface);
        }
        surface.restore();
        adapt(this,0,0);
    }
    void adapt(View v,int left,int top){
        if(v instanceof ViewGroup){
            ViewGroup parent=(ViewGroup)v;
            for(int i=0;i<parent.getChildCount();i++){
                View child=parent.getChildAt(i);
                adapt(child,left+child.getLeft()-parent.getScrollX(),top+child.getTop()-parent.getScrollY());
            }
            return;
        }
        if(!(v instanceof ClearInk.Icon)&&!(v instanceof ClearInk.Label))return;
        int width=v.getWidth();
        if(v instanceof ClearInk.Label&&header){
            TextView t=(TextView)v;
            width=Math.min(width,(int)t.getPaint().measureText(t.getText().toString()));
        }
        int luma=0,min=255,max=0;
        for(int i=1;i<=5;i++)for(int j=1;j<=3;j++){
            int sx=(left+width*i/6)*sample.getWidth()/getWidth();
            int sy=(top+v.getHeight()*j/4)*sample.getHeight()/getHeight();
            int value=sample.getPixel(Math.max(0,Math.min(sample.getWidth()-1,sx)),Math.max(0,Math.min(sample.getHeight()-1,sy)));
            int luminance=(54*Color.red(value)+183*Color.green(value)+19*Color.blue(value))/256;
            min=Math.min(min,luminance);max=Math.max(max,luminance);luma+=luminance;
        }
        luma/=15;boolean busy=max-min>86||luma>=94&&luma<=169;
        if(v instanceof ClearInk.Icon)((ClearInk.Icon)v).adapt(luma,busy);
        else ((ClearInk.Label)v).adapt(luma,busy);
    }
    protected void onDraw(Canvas c){
        if(handle){
            float x=a.left?a.dp(16):getWidth()-a.dp(16),y=getHeight()*.5f,dir=a.left?1:-1;
            clip.reset();clip.moveTo(x,y-a.dp(13));clip.lineTo(x+dir*a.dp(7),y);clip.lineTo(x,y+a.dp(13));
            paint.setStyle(Paint.Style.STROKE);paint.setStrokeCap(Paint.Cap.ROUND);paint.setStrokeJoin(Paint.Join.ROUND);
            paint.setColor(0xdfffffff);paint.setStrokeWidth(a.dp(3.6f));c.drawPath(clip,paint);
            paint.setColor(0xff5c488e);paint.setStrokeWidth(a.dp(1.8f));c.drawPath(clip,paint);
            return;
        }
        paint.setStyle(Paint.Style.FILL);paint.setShader(null);paint.setColor(Color.WHITE);
        if(sample!=null){
            updateSample();
            if(shader!=null&&c.isHardwareAccelerated()){
                shader.apply(this);c.drawRoundRect(rim,rad,rad,paint);
                paint.setStyle(Paint.Style.STROKE);paint.setStrokeWidth(Math.max(1f,a.density*.52f));paint.setShader(border);
                c.drawRoundRect(rim,rad,rad,paint);paint.setShader(null);return;
            }
            c.save();c.clipPath(clip);
            // Earlier Android versions draw the mesh only around the rim.
            Path clear=new Path();
            float inner=Math.max(0,rad-middle.left);
            clear.addRoundRect(middle,inner,inner,Path.Direction.CW);c.clipOutPath(clear);
            c.drawBitmapMesh(sample,cols,rows,mesh,0,null,0,paint);
            if(pressure>.01f){paint.setColor(Color.argb((int)(34*pressure),255,255,255));c.drawCircle(tx,ty,a.dp(38),paint);}
            c.restore();
        }else{paint.setColor(a.panel);c.drawRoundRect(rim,rad,rad,paint);}
        paint.setColor(Color.WHITE);paint.setStyle(Paint.Style.STROKE);paint.setStrokeWidth(1.4f);
        paint.setShader(border);c.drawRoundRect(rim,rad,rad,paint);paint.setShader(null);
    }
    @Override protected void dispatchDraw(Canvas c){
        super.dispatchDraw(c);
        if(rollout<=0||rollout>=1)return;
        float y=getHeight()*rollout,band=a.dp(10)*(1-rollout);
        Paint fold=new Paint(Paint.ANTI_ALIAS_FLAG);
        fold.setShader(new LinearGradient(0,y-band,0,y,
            new int[]{0x00ffffff,0x32ffffff,0x22636b80},null,Shader.TileMode.CLAMP));
        c.drawRoundRect(new RectF(2,Math.max(0,y-band),getWidth()-2,y),band,band,fold);
    }
    void pressure(boolean down){
        if(press!=null)press.cancel();
        if(!down)pressure=Math.max(.55f,pressure);
        press=ValueAnimator.ofFloat(pressure,down?1f:0f);press.setDuration(down?105:380);
        press.setInterpolator(down?new DecelerateInterpolator():new OvershootInterpolator(2.02f));
        press.addUpdateListener(v->{
            pressure=(float)v.getAnimatedValue();
            float wide=Math.min(1,getWidth()/(float)Math.max(1,getHeight()));
            setPivotX(header?getWidth()*.5f:tx);setPivotY(ty);
            setScaleX(1-(header?.012f:.052f)*pressure);
            setScaleY(1-(wide<.7f?.009f:.054f)*pressure);invalidate();
        });
        press.start();
    }
    @Override public boolean dispatchTouchEvent(MotionEvent e){
        if(!handle&&!a.reduced()){
            int event=e.getActionMasked();
            if(event==MotionEvent.ACTION_DOWN){animate().cancel();tx=e.getX();ty=e.getY();pressure(true);}
            if(event==MotionEvent.ACTION_MOVE){tx=e.getX();ty=e.getY();invalidate();}
            if(event==MotionEvent.ACTION_UP||event==MotionEvent.ACTION_CANCEL)pressure(false);
        }
        return super.dispatchTouchEvent(e);
    }
    protected void onDetachedFromWindow(){if(press!=null)press.cancel();super.onDetachedFromWindow();}
    void pop(){
        if(a.reduced()||handle)return;
        setPivotX(a.left?0:getLayoutParams().width);setPivotY(getLayoutParams().height/2f);
        setScaleX(.36f);setScaleY(.22f);setAlpha(.25f);
        animate().scaleX(1).scaleY(1).alpha(1).setInterpolator(new OvershootInterpolator(1.32f)).setDuration(334).start();
    }
}
