package com.lumenpdf.reader;

import android.os.*;
import android.print.*;
import com.tom_roush.pdfbox.pdmodel.*;
import com.tom_roush.pdfbox.io.MemoryUsageSetting;
import java.io.*;
import java.util.*;
import java.util.concurrent.*;

// Android's print spooler owns the destination and device-specific print settings.
final class PdfPrint extends PrintDocumentAdapter {
    final File source;
    final int count;
    final String title;
    final ExecutorService worker=Executors.newSingleThreadExecutor();
    final Handler ui=new Handler(Looper.getMainLooper());
    PdfPrint(File file,int pages,String name){source=file;count=pages;title=name;}
    public void onLayout(PrintAttributes old,PrintAttributes current,CancellationSignal cancel,LayoutResultCallback cb,Bundle extras){
        if(cancel.isCanceled()){cb.onLayoutCancelled();return;}
        PrintDocumentInfo info=new PrintDocumentInfo.Builder(title).setContentType(PrintDocumentInfo.CONTENT_TYPE_DOCUMENT).setPageCount(count).build();
        cb.onLayoutFinished(info,!current.equals(old));
    }
    public void onWrite(PageRange[] pages,ParcelFileDescriptor dest,CancellationSignal cancel,WriteResultCallback cb){
        worker.execute(()->{
            BitSet use=new BitSet(count);
            ArrayList<PageRange> ranges=new ArrayList<>();
            try(OutputStream out=new ParcelFileDescriptor.AutoCloseOutputStream(dest)){
                for(PageRange r:pages)if(r.getStart()<count)use.set(r.getStart(),Math.min(count-1,r.getEnd())+1);
                if(use.isEmpty())throw new IOException();
                if(use.cardinality()==count){
                    try(InputStream in=new FileInputStream(source)){
                        byte[] buffer=new byte[65536];int n;
                        while(!cancel.isCanceled()&&(n=in.read(buffer))!=-1)out.write(buffer,0,n);
                    }
                    ranges.add(PageRange.ALL_PAGES);
                }else{
                    for(int i=use.nextSetBit(0);i>=0;i=use.nextSetBit(use.nextClearBit(i)))
                        ranges.add(new PageRange(i,use.nextClearBit(i)-1));
                    try(PDDocument input=PDDocument.load(source,MemoryUsageSetting.setupMixed(8388608).setTempDir(source.getParentFile()));
                        PDDocument selected=new PDDocument()){
                        for(int i=use.nextSetBit(0);i>=0&&!cancel.isCanceled();i=use.nextSetBit(i+1)){
                            PDPage page=input.getPage(i);
                            PDPage copy=selected.importPage(page);
                            copy.setResources(page.getResources());
                        }
                        if(!cancel.isCanceled())selected.save(out);
                    }
                }
            }catch(Exception|OutOfMemoryError|LinkageError ex){
                ui.post(()->{if(cancel.isCanceled())cb.onWriteCancelled();else cb.onWriteFailed("Could not prepare the selected pages.");});return;
            }
            ui.post(()->{if(cancel.isCanceled())cb.onWriteCancelled();else cb.onWriteFinished(ranges.toArray(new PageRange[0]));});
        });
    }
    public void onFinish(){worker.execute(()->source.delete());worker.shutdown();}
}
