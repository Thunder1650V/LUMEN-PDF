package com.lumenpdf.reader;

import android.graphics.*;
import android.view.*;
import android.widget.*;
import android.text.*;
import java.util.Locale;

final class ColourWheel extends View {
    final Paint paint=new Paint(Paint.ANTI_ALIAS_FLAG);
    final float[] hsv=new float[3];
    final MainActivity a;
    final boolean mini;
    float cx,cy,r;
    Shader hues,white;
    Runnable changed;
    ColourWheel(MainActivity ctx,int initial,boolean small){
        super(ctx);a=ctx;mini=small;Color.colorToHSV(initial,hsv);
        if(small)hsv[2]=1;
        setContentDescription(small?"Customized selector":"Drag to choose hue and saturation, or enter a HEX colour below");
    }
    protected void onSizeChanged(int w,int h,int ow,int oh){
        cx=w/2f;cy=h/2f;r=Math.max(1,Math.min(cx,cy)-a.dp(mini?9:12));
        int[] stops=new int[13];
        for(int i=0;i<stops.length;i++)stops[i]=Color.HSVToColor(new float[]{(360-30*i)%360,1,1});
        hues=new SweepGradient(cx,cy,stops,null);
        white=new RadialGradient(cx,cy,r,Color.WHITE,0x00ffffff,Shader.TileMode.CLAMP);
    }
    protected void onDraw(Canvas c){
        paint.setStyle(Paint.Style.FILL);paint.setShader(hues);c.drawCircle(cx,cy,r,paint);
        paint.setShader(white);c.drawCircle(cx,cy,r,paint);paint.setShader(null);
        paint.setColor(Color.argb(Math.round(255*(1-hsv[2])),0,0,0));c.drawCircle(cx,cy,r,paint);
        if(mini){paint.setColor(a.panel);c.drawCircle(cx,cy,r*.43f,paint);return;}
        float angle=(float)Math.toRadians(-hsv[0]);
        float x=cx+(float)Math.cos(angle)*r*hsv[1],y=cy+(float)Math.sin(angle)*r*hsv[1];
        paint.setStyle(Paint.Style.STROKE);paint.setColor(0xff22202b);
        paint.setStrokeWidth(a.dp(4));c.drawCircle(x,y,a.dp(9),paint);
        paint.setStrokeWidth(a.dp(2));paint.setColor(Color.WHITE);c.drawCircle(x,y,a.dp(9),paint);
    }
    public boolean onTouchEvent(MotionEvent e){
        if(mini)return super.onTouchEvent(e);
        int action=e.getActionMasked();
        if(action==MotionEvent.ACTION_DOWN)getParent().requestDisallowInterceptTouchEvent(true);
        if(action==MotionEvent.ACTION_UP||action==MotionEvent.ACTION_CANCEL)getParent().requestDisallowInterceptTouchEvent(false);
        if(action==MotionEvent.ACTION_CANCEL)return true;
        float x=e.getX()-cx,y=e.getY()-cy;
        hsv[0]=(float)((360-Math.toDegrees(Math.atan2(y,x)))%360);
        hsv[1]=Math.min(1,(float)Math.hypot(x,y)/r);
        changed.run();return true;
    }
    static void show(MainActivity a){
        LinearLayout box=a.sheet("Customized selector");
        ColourWheel wheel=new ColourWheel(a,a.custom,false);
        box.addView(wheel,-1,a.dp(Math.min(288,Math.max(174,a.getResources().getConfiguration().screenHeightDp/3))));
        LinearLayout head=a.row();a.fill(head,a.text("Brightness",14,a.muted,true));
        TextView percent=a.text("",14,a.fg,true);head.addView(percent);box.addView(head);
        SeekBar bar=new SeekBar(a);bar.setMax(100);bar.setProgress(Math.round(100*wheel.hsv[2]));bar.setContentDescription("Brightness");
        box.addView(bar,-1,a.dp(48));
        LinearLayout row=a.row();View preview=new View(a);row.addView(preview,a.dp(46),a.dp(46));a.gap(row,12);
        EditText hex=a.input(null,"#RRGGBB");hex.setSingleLine(true);hex.setContentDescription("HEX colour");
        hex.setFilters(new InputFilter[]{new InputFilter.LengthFilter(7),new InputFilter.AllCaps()});
        a.fill(row,hex);box.addView(row);a.gap(box,16);
        boolean[] setting={false};
        Runnable render=()->{
            preview.setBackground(a.shape(Color.HSVToColor(wheel.hsv),23));
            percent.setText(Math.round(wheel.hsv[2]*100)+"%");wheel.invalidate();
        };
        wheel.changed=()->{
            setting[0]=true;render.run();hex.setText(String.format(Locale.ROOT,"#%06X",Color.HSVToColor(wheel.hsv)&0xffffff));
            hex.setSelection(hex.length());setting[0]=false;
        };
        wheel.changed.run();
        bar.setOnSeekBarChangeListener(new SeekBar.OnSeekBarChangeListener(){
            public void onStartTrackingTouch(SeekBar b){}
            public void onStopTrackingTouch(SeekBar b){}
            public void onProgressChanged(SeekBar b,int p,boolean user){if(user){wheel.hsv[2]=p/100f;wheel.changed.run();}}
        });
        hex.addTextChangedListener(new TextWatcher(){
            public void beforeTextChanged(CharSequence s,int st,int n,int after){}
            public void onTextChanged(CharSequence s,int st,int before,int n){}
            public void afterTextChanged(Editable text){
                if(setting[0]||!text.toString().matches("#?[a-fA-F0-9]{6}"))return;
                Color.colorToHSV(Color.parseColor("#"+text.toString().replace("#","")),wheel.hsv);
                bar.setProgress(Math.round(wheel.hsv[2]*100));render.run();
            }
        });
        box.addView(a.chip("Use colour",true,()->{
            String value=hex.getText().toString().replaceFirst("^#","");
            if(!value.matches("[0-9A-Fa-f]{6}")){hex.setError("Use six hex digits");return;}
            a.custom=Color.parseColor("#"+value);a.dismiss();a.chooseColour(5);
        }));
    }
}
