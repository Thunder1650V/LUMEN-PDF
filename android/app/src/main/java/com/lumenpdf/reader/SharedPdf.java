package com.lumenpdf.reader;

import android.content.*;
import android.database.*;
import android.net.Uri;
import android.os.ParcelFileDescriptor;
import android.provider.OpenableColumns;
import java.io.*;
import java.util.*;

// Each share grants read access to just one random, short-lived export.
public final class SharedPdf extends ContentProvider {
    static File directory(Context c){return new File(c.getCacheDir(),"outgoing");}
    static File create(Context c)throws IOException{
        File dir=directory(c);
        if(!dir.isDirectory()&&!dir.mkdir())throw new IOException("Cache unavailable");
        return new File(dir,UUID.randomUUID()+".pdf");
    }
    public boolean onCreate(){
        File[] files=directory(getContext()).listFiles();
        if(files!=null)for(File f:files)if(f.lastModified()<System.currentTimeMillis()-86400000L)f.delete();
        return true;
    }
    static void send(MainActivity a,File pdf,String title){
        Uri uri=new Uri.Builder().scheme("content").authority("com.lumenpdf.reader.share")
            .appendPath(pdf.getName()).appendPath(title).build();
        Intent i=new Intent(Intent.ACTION_SEND).setType("application/pdf").putExtra(Intent.EXTRA_STREAM,uri)
            .putExtra(Intent.EXTRA_TITLE,title).addFlags(Intent.FLAG_GRANT_READ_URI_PERMISSION);
        i.setClipData(ClipData.newRawUri(title,uri));
        a.startActivity(Intent.createChooser(i,"Share PDF"));
    }
    File resolve(Uri u){
        List<String> p=u.getPathSegments();
        if(p.size()!=2||!p.get(0).matches("[a-f0-9-]{36}\\.pdf"))throw new IllegalArgumentException();
        return new File(directory(getContext()),p.get(0));
    }
    public ParcelFileDescriptor openFile(Uri uri,String mode)throws FileNotFoundException{
        if(!"r".equals(mode))throw new FileNotFoundException();
        return ParcelFileDescriptor.open(resolve(uri),ParcelFileDescriptor.MODE_READ_ONLY);
    }
    public String getType(Uri u){return "application/pdf";}
    public Cursor query(Uri u,String[] cols,String sel,String[] args,String order){
        File f=resolve(u);
        if(cols==null)cols=new String[]{OpenableColumns.DISPLAY_NAME,OpenableColumns.SIZE};
        MatrixCursor c=new MatrixCursor(cols);
        if(f.isFile()){
            MatrixCursor.RowBuilder row=c.newRow();
            for(String key:cols){
                if(OpenableColumns.DISPLAY_NAME.equals(key))row.add(u.getLastPathSegment());
                else if(OpenableColumns.SIZE.equals(key))row.add(f.length());else row.add(null);
            }
        }
        return c;
    }
    public Uri insert(Uri u,ContentValues v){throw new UnsupportedOperationException();}
    public int delete(Uri u,String s,String[] a){throw new UnsupportedOperationException();}
    public int update(Uri u,ContentValues v,String s,String[] a){throw new UnsupportedOperationException();}
}
