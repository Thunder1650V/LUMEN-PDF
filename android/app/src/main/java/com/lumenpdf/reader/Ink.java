package com.lumenpdf.reader;

import android.graphics.*;
import com.tom_roush.pdfbox.pdmodel.PDPageContentStream;
import com.tom_roush.pdfbox.pdmodel.graphics.state.PDExtendedGraphicsState;
import java.io.IOException;

// Shared geometry for previews and PDF export. Width changes are distance based,
// so finger sampling rate cannot change the shape of a finished mark.
final class Ink {
    static final String[] NAMES={"Monoline","Fountain","Fineliner","Chisel","Round brush","Flat brush","Soft brush","Dry brush"};
    interface Segment {void line(float x,float y,float xx,float yy,float width,float alpha)throws IOException;}
    static void trace(Mark m,float w,float h,Segment out)throws IOException{
        float base=m.unit*w,total=0;
        for(int i=1;i<m.size();i++)total+=(float)Math.hypot((m.x(i)-m.x(i-1))*w,(m.y(i)-m.y(i-1))*h);
        float distance=0;
        for(int i=0;i<Math.max(1,m.size()-1);i++){
            int j=Math.min(i+1,m.size()-1);
            float x=m.x(i)*w,y=m.y(i)*h,xx=m.x(j)*w,yy=m.y(j)*h;
            float len=(float)Math.hypot(xx-x,yy-y),t=total>0?(distance+len*.5f)/total:.5f;
            float angle=(float)Math.atan2(yy-y,xx-x),size=base,alpha=1;
            if(m.nib==1)size*=.25f+.75f*(float)Math.pow(Math.sin(Math.PI*t),.5);
            if(m.nib==2)size*=.45f;
            if(m.nib==3)size*=.3f+.7f*Math.abs((float)Math.sin(angle-.7));
            if(m.nib==4)size*=1.6f*(.3f+.7f*(float)Math.sin(Math.PI*t));
            if(m.nib==5)size*=1.7f*(.3f+.7f*Math.abs((float)Math.sin(angle)));
            if(m.nib==6){
                for(int k=4;k>=1;k--)out.line(x,y,xx,yy,base*k*.65f,.07f);
            }else if(m.nib==7){
                for(int k=0;k<5;k++){
                    float off=(k-2)*base*.3f;
                    out.line(x+off,y,xx+off,yy,base*.13f,k%2==0?.6f:.32f);
                }
            }else out.line(x,y,xx,yy,Math.max(.1f,size),alpha);
            distance+=len;
        }
    }
    static void draw(Mark m,Canvas c,RectF rect,Paint p){
        p.setStyle(Paint.Style.STROKE);p.setStrokeCap(Paint.Cap.ROUND);
        c.save();c.translate(rect.left,rect.top);
        if(m.nib==6){
            Path path=new Path();path.moveTo(m.x(0)*rect.width(),m.y(0)*rect.height());
            for(int i=1;i<m.size();i++)path.lineTo(m.x(i)*rect.width(),m.y(i)*rect.height());
            if(m.size()==1)path.lineTo(m.x(0)*rect.width()+.01f,m.y(0)*rect.height());
            p.setStrokeJoin(Paint.Join.ROUND);p.setAlpha(18);
            for(int k=4;k>=1;k--){p.setStrokeWidth(m.unit*rect.width()*k*.65f);c.drawPath(path,p);}
            c.restore();return;
        }
        try{trace(m,rect.width(),rect.height(),(x,y,xx,yy,w,a)->{
            p.setStrokeWidth(w);p.setAlpha(Math.round(a*255));
            if(x==xx&&y==yy)xx+=.01f;
            c.drawLine(x,y,xx,yy,p);
        });}catch(IOException impossible){throw new AssertionError(impossible);}
        c.restore();
    }
    static void export(Mark m,PDPageContentStream s,float w,float h)throws IOException{
        s.setStrokingColor(Color.red(m.color)/255f,Color.green(m.color)/255f,Color.blue(m.color)/255f);
        s.setLineCapStyle(1);s.setLineJoinStyle(1);
        if(m.nib==6){
            PDExtendedGraphicsState state=new PDExtendedGraphicsState();state.setStrokingAlphaConstant(18/255f);s.setGraphicsStateParameters(state);
            for(int k=4;k>=1;k--){
                s.setLineWidth(m.unit*w*k*.65f);s.moveTo(m.x(0)*w,m.y(0)*h);
                for(int i=1;i<m.size();i++)s.lineTo(m.x(i)*w,m.y(i)*h);
                if(m.size()==1)s.lineTo(m.x(0)*w+.01f,m.y(0)*h);
                s.stroke();
            }return;
        }
        java.util.HashMap<Float,PDExtendedGraphicsState> states=new java.util.HashMap<>();
        trace(m,w,h,(x,y,xx,yy,width,alpha)->{
            PDExtendedGraphicsState state=states.get(alpha);
            if(state==null){state=new PDExtendedGraphicsState();state.setStrokingAlphaConstant(alpha);states.put(alpha,state);}
            s.setGraphicsStateParameters(state);s.setLineWidth(width);
            s.moveTo(x,y);s.lineTo(x==xx&&y==yy?xx+.01f:xx,yy);s.stroke();
        });
    }
}
