package com.lumenpdf.reader;

import android.animation.ValueAnimator;
import android.graphics.*;
import android.view.*;
import android.view.animation.DecelerateInterpolator;
import android.widget.*;

// Three independent glass surfaces, each with its own scroll viewport.
final class AnnotationMenus {
    final MainActivity a;
    Glass menu,variants;
    AnnotationMenus(MainActivity a){this.a=a;}
    void remove(Glass g){
        if(g==null)return;
        g.animate().cancel();
        if(a.pages!=null)a.pages.glasses.remove(g);
        if(g.getParent() instanceof android.view.ViewGroup)((android.view.ViewGroup)g.getParent()).removeView(g);
    }
    void close(){remove(variants);remove(menu);variants=null;menu=null;}
    boolean back(){
        if(variants!=null){remove(variants);variants=null;return true;}
        if(menu!=null){close();return true;}return false;
    }
    void toggle(){
        if(menu!=null){close();return;}
        if(a.book==null||a.book.readOnly||a.checking){a.toast("Document busy or read only");return;}
        a.removeGlass(a.palette);a.palette=null;
        LinearLayout list=a.column();
        menu=tile(list,0);
        row(list,"Pen  ›",()->presets(false));
        row(list,"Brush  ›",()->presets(true));
        row(list,"Highlight",()->select(Mark.HIGHLIGHT));
        row(list,"Eraser",()->select(Mark.ERASE));
        row(list,"Stroke size",()->{close();a.editor.strokeSize();});
        row(list,"Eraser size",()->{close();a.editor.eraserSize();});
        row(list,"Colour",()->{close();a.palette();});
        rollout(menu);
    }
    void row(LinearLayout list,String name,Runnable action){
        TextView v=a.text(name,14,a.fg,true);
        v.setGravity(Gravity.CENTER_VERTICAL);v.setPadding(a.dp(12),0,a.dp(8),0);
        v.setMinHeight(Math.max(a.pageDp(48),a.dp(44)));
        a.bind(v,name,action);v.setTooltipText(name);v.setFocusable(true);
        list.addView(v,-1,-2);
    }
    Glass tile(LinearLayout list,int depth){
        Glass g=new Glass(a,a.pages,false);g.compact=true;
        ScrollView scroll=new ScrollView(a);scroll.setVerticalScrollBarEnabled(true);
        list.setPadding(0,a.dp(8),0,a.dp(8));scroll.addView(list);
        scroll.setOnScrollChangeListener((v,x,y,ox,oy)->{g.dirty=true;g.invalidate();});
        g.addView(scroll,-1,-1);
        int gap=a.dp(7),edge=a.dp(8);
        int mainLeft=a.tools.getLeft(),mainRight=a.tools.getRight();
        int available=a.left?a.center.getWidth()-mainRight-edge:mainLeft-edge;
        int width=Math.min(a.dp(152),Math.max(a.dp(96),(available-gap*2)/2));
        int x=a.left?mainRight+gap+depth*(width+gap):mainLeft-gap-width-depth*(width+gap);
        x=Math.max(edge,Math.min(a.center.getWidth()-width-edge,x));
        int top=Math.max(a.topInset()+edge,Math.min(a.tools.getTop(),a.center.getHeight()-a.dp(280)));
        int room=Math.max(a.dp(48),a.center.getHeight()-top-a.dp(84));
        int height=Math.min(room,Math.max(a.pageDp(48),a.dp(44))*(depth==0?7:5)+a.dp(depth==0?16:88));
        FrameLayout.LayoutParams lp=new FrameLayout.LayoutParams(width,height,Gravity.TOP|Gravity.LEFT);
        lp.leftMargin=x;lp.topMargin=top;a.center.addView(g,lp);
        return g;
    }
    void rollout(Glass g){
        if(a.reduced())return;
        g.setClipBounds(new Rect(0,0,1,1));g.rollout=0;
        g.post(()->{
            if(!g.isAttachedToWindow())return;
            ValueAnimator v=ValueAnimator.ofFloat(0,1);v.setDuration(340);v.setInterpolator(new DecelerateInterpolator(1.5f));
            v.addUpdateListener(anim->{
                if(!g.isAttachedToWindow()){anim.cancel();return;}
                float t=(float)anim.getAnimatedValue();g.rollout=t;g.invalidate();
                g.setClipBounds(new Rect(0,0,g.getWidth(),Math.max(1,Math.round(g.getHeight()*t))));
                g.setTranslationY(-a.dp(8)*(1-t));g.setAlpha(.5f+.5f*t);
            });v.start();
        });
    }
    void select(int tool){a.tool=a.lastTool=tool;a.selectionPulse=true;a.updateTools(false);}
    void presets(boolean brush){
        remove(variants);
        LinearLayout list=a.column();variants=tile(list,1);
        row(list,brush?"Brushes · Back":"Pens · Back",()->{remove(variants);variants=null;});
        for(int i=brush?4:0;i<(brush?8:4);i++){
            final int nib=i;
            LinearLayout item=a.column();
            row(item,Ink.NAMES[i]+(a.nib==i?" ✓":""),()->{
                a.nib=nib;a.pref.edit().putInt("nib",nib).apply();select(Mark.PEN);
            });
            View sample=new View(a){
                final Paint p=new Paint(3);
                protected void onDraw(Canvas c){
                    Mark m=new Mark(0,Mark.PEN,((TextView)item.getChildAt(0)).getCurrentTextColor());m.nib=nib;m.unit=.035f;
                    for(int k=0;k<20;k++)m.add(.1f+k*.04f,.5f+.18f*(float)Math.sin(k*.3f));
                    m.draw(c,new RectF(0,0,getWidth(),getHeight()),p);
                }
            };
            sample.setImportantForAccessibility(View.IMPORTANT_FOR_ACCESSIBILITY_NO);
            item.addView(sample,-1,a.dp(18));sample.setOnClickListener(v->{a.nib=nib;a.pref.edit().putInt("nib",nib).apply();select(Mark.PEN);});list.addView(item);
        }
        rollout(variants);
    }
}
