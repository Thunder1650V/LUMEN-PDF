package com.lumenpdf.reader;

import android.graphics.*;
import android.graphics.drawable.*;
import android.widget.*;
import android.text.TextPaint;

// The lens has no fill. Contrast follows individual glyphs, independently across a mixed page.
final class ClearInk {
    static final int DARK=0xff111218,BRIGHT=0xffffffff;
    static int choose(int luma,int previous){
        if(previous!=0&&luma>=109&&luma<=150)return previous;
        return luma>=130?DARK:BRIGHT;
    }
    static final class Label extends TextView {
        final MainActivity a;
        int ink; boolean busy;
        Label(MainActivity a){super(a);this.a=a;}
        void adapt(int light,boolean mixed){
            if(busy!=mixed){busy=mixed;invalidate();}
            int next=choose(light,ink);
            if(ink!=next){ink=next;setTextColor(ink);}
        }
        protected void onDraw(Canvas c){
            if(busy&&ink!=0&&getLayout()!=null){
                TextPaint p=getPaint();
                int was=p.getColor();float width=p.getStrokeWidth();
                Paint.Style style=p.getStyle();Paint.Join join=p.getStrokeJoin();
                p.setStyle(Paint.Style.STROKE);p.setStrokeWidth(a.density*1.65f);
                p.setStrokeJoin(Paint.Join.ROUND);
                p.setColor(ink==DARK?0xf5ffffff:0xdb080910);
                c.save();c.translate(getCompoundPaddingLeft(),getTotalPaddingTop());
                getLayout().draw(c);c.restore();
                p.setStyle(style);p.setStrokeJoin(join);p.setStrokeWidth(width);p.setColor(was);
            }
            super.onDraw(c);
        }
    }
    static final class Icon extends ImageButton {
        final MainActivity a;
        int ink; boolean busy;
        final Paint halo=new Paint(3);
        Bitmap mask;
        Icon(MainActivity a){super(a);this.a=a;}
        void adapt(int light,boolean mixed){
            if(busy!=mixed){busy=mixed;invalidate();}
            if(getBackground()!=null||getDrawable() instanceof GradientDrawable){
                ink=0;return;
            }
            int next=choose(light,ink);
            if(ink!=next){ink=next;setColorFilter(ink);}
        }
        protected void onDraw(Canvas c){
            if(busy&&ink!=0&&getDrawable()!=null&&getBackground()==null){
                if(mask==null||mask.getWidth()!=getWidth()||mask.getHeight()!=getHeight()){
                    mask=Bitmap.createBitmap(getWidth(),getHeight(),Bitmap.Config.ALPHA_8);
                    super.onDraw(new Canvas(mask));
                }
                halo.setColor(ink==DARK?0xaaffffff:0x99090910);
                float d=a.density*.84f;
                c.drawBitmap(mask,-d,0,halo);c.drawBitmap(mask,d,0,halo);
                c.drawBitmap(mask,0,-d,halo);c.drawBitmap(mask,0,d,halo);
            }
            super.onDraw(c);
        }
    }
}
