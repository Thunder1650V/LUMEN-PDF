package com.lumenpdf.reader;

import android.view.*;
import android.view.animation.*;

// The handle owns the gesture from down to release. No move reaches the PDF.
final class PullTools implements View.OnTouchListener {
    final MainActivity a;
    final Glass dock,arrow;
    float start,amount;
    boolean dragging;
    PullTools(MainActivity a,Glass dock,Glass arrow){this.a=a;this.dock=dock;this.arrow=arrow;}
    public boolean onTouch(View view,MotionEvent e){
        int action=e.getActionMasked();
        if(action==MotionEvent.ACTION_DOWN){
            start=e.getRawX();amount=0;dragging=false;
            arrow.animate().cancel();dock.animate().cancel();
            arrow.getParent().requestDisallowInterceptTouchEvent(true);return true;
        }
        float delta=(e.getRawX()-start)*(a.left?1:-1);
        if(action==MotionEvent.ACTION_MOVE&&delta>a.dp(5)&&!a.book.readOnly)dragging=true;
        if(dragging&&action==MotionEvent.ACTION_MOVE){
            amount=Math.min(1,Math.max(0,delta/a.dp(82)));
            dock.setVisibility(View.VISIBLE);
            dock.setPivotX(a.left?0:dock.getWidth());dock.setPivotY(dock.getHeight()/2f);
            dock.setAlpha(.17f+amount*.83f);arrow.setAlpha(1-amount);
            if(!a.reduced()){
                dock.setTranslationX((a.left?-1:1)*a.dp(16)*(1-amount));
                float stretch=Math.min(.06f,Math.max(0,(delta/a.dp(82)-1)*.15f));
                dock.setScaleX(.22f+amount*.78f+stretch);dock.setScaleY(.12f+amount*.88f+stretch*.55f);
            }
        }
        if(action==MotionEvent.ACTION_UP||action==MotionEvent.ACTION_CANCEL){
            arrow.getParent().requestDisallowInterceptTouchEvent(false);
            if(!dragging){
                if(action==MotionEvent.ACTION_UP&&Math.abs(delta)<a.dp(16))arrow.performClick();
                return true;
            }
            boolean open=action==MotionEvent.ACTION_UP&&delta>=a.dp(27);
            if(open){
                a.tool=a.lastTool;arrow.setVisibility(View.GONE);
                dock.animate().scaleX(1).scaleY(1).translationX(0).alpha(1)
                    .setDuration(a.reduced()?0:360).setInterpolator(new OvershootInterpolator(1.8f)).start();
            }else{
                arrow.animate().alpha(1).setDuration(a.reduced()?0:145).start();
                dock.animate().scaleX(a.reduced()?1:.2f).scaleY(a.reduced()?1:.15f).alpha(0)
                    .setDuration(a.reduced()?0:170).withEndAction(()->dock.setVisibility(View.INVISIBLE)).start();
            }
        }
        return true;
    }
}
