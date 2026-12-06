# Whole resolved label artwork, never reusable font/glyph software. Source uses
# these installed system fonts. The source and font bytes are pinned in each
# artwork receipt; no font binary is copied. Ordinary generated graphic use only.
param([Parameter(Mandatory=$true)][string]$Requests,[Parameter(Mandatory=$true)][string]$Data,[switch]$RegenerateProfile)
$ErrorActionPreference='Stop'
if($PSVersionTable.PSEdition -eq 'Core'){ $extra=@();if($RegenerateProfile){$extra+='-RegenerateProfile'}; & powershell.exe -NoProfile -ExecutionPolicy Bypass -File $PSCommandPath -Requests $Requests -Data $Data @extra; exit $LASTEXITCODE }
Add-Type -AssemblyName System.Drawing
Add-Type -ReferencedAssemblies System.Drawing -TypeDefinition @'
using System;
using System.Collections.Generic;
using System.Drawing;
using System.Drawing.Drawing2D;
public static class SourceFrontageArtwork {
 static void Line(GraphicsPath output,FontFamily font,string text,float size,float y,float max) {
  using(var line=new GraphicsPath()) {
   line.AddString(text,font,(int)FontStyle.Bold,size,new PointF(0,0),StringFormat.GenericTypographic);
   var b=line.GetBounds();var sx=Math.Min(1,max/b.Width);
   using(var m=new Matrix(sx,0,0,1,256-(b.X+b.Width/2)*sx,y-b.Y-b.Height/2)){line.Transform(m);output.AddPath(line,false);}
  }
 }
 public static object Make(string role,string text) {
  if(text.Length==0 || text.Length>160)throw new Exception("actual label text bound");
  var family=role=="house"?"Arial Narrow":role=="street"?"Impact":null;
  if(family==null)throw new Exception("Source label font role");
  using(var font=new FontFamily(family)) using(var path=new GraphicsPath()) {
   if(role=="street") {
    var lines=text.Split('\n');if(lines.Length!=2)throw new Exception("actual street title and caption required");
    var title=lines[0];var words=title.Split(' ');float width;
    using(var measure=new GraphicsPath()){measure.AddString(title,font,(int)FontStyle.Bold,78,new PointF(0,0),StringFormat.GenericTypographic);width=measure.GetBounds().Width;}
    if(width>540&&words.Length>1){int split=1;for(int i=2;i<words.Length;i++)if(Math.Abs(String.Join(" ",words,0,i).Length-title.Length/2.0)<Math.Abs(String.Join(" ",words,0,split).Length-title.Length/2.0))split=i;Line(path,font,String.Join(" ",words,0,split),56,81,440);Line(path,font,String.Join(" ",words,split,words.Length-split),56,139,440);}
    else Line(path,font,title,78,115,440);
    Line(path,font,lines[1],37,189,432);
   }else path.AddString(text,font,(int)FontStyle.Bold,64,new PointF(0,0),StringFormat.GenericTypographic);
   path.Flatten(null,0.02f);
   var b=path.GetBounds();var points=path.PathPoints;var types=path.PathTypes;
   if(points.Length>16384)throw new Exception("whole label contour work bound");
   var contours=new List<float[][]>();var current=new List<float[]>();
   for(int i=0;i<points.Length;i++) {
    if((types[i]&7)==0 && current.Count>0){contours.Add(current.ToArray());current.Clear();}
    current.Add(new float[]{points[i].X,points[i].Y});
    if((types[i]&128)!=0){contours.Add(current.ToArray());current.Clear();}
   }
   if(current.Count>0)throw new Exception("unclosed Source text artwork");
   return new {bounds=role=="street"?new float[]{0,0,512,256}:new float[]{b.X,b.Y,b.Width,b.Height},contours=contours.ToArray()};
  }
 }
}
'@
$repo=Split-Path $PSScriptRoot -Parent
$requestPath=(Resolve-Path -LiteralPath $Requests).Path
if((Get-Item -LiteralPath $requestPath).Length -gt 2MB){throw 'actual resolved request byte bound'}
$inputRequests=Get-Content -LiteralPath $requestPath -Encoding UTF8 -Raw|ConvertFrom-Json
# Accept the canonical actual-source preflight, or the historical explicit array.
$inventory=$inputRequests.PSObject.Properties['requests']
$rows=if($inventory){@($inputRequests.requests)}else{@($inputRequests)}
if($inventory){
 if($inputRequests.version -ne 2 -or $inputRequests.source_index_sha256 -cnotmatch '^[a-f0-9]{64}$'){throw 'actual frontage inventory provenance'}
 $indexHash=(Get-FileHash -LiteralPath (Join-Path $Data 'index.json') -Algorithm SHA256).Hash.ToLowerInvariant()
 if($indexHash -cne $inputRequests.source_index_sha256){throw 'actual frontage inventory belongs to another map index'}
}
if($rows.Count -gt 8192){throw 'resolved artwork request count'}
$output=Join-Path (Resolve-Path -LiteralPath $Data).Path 'native-frontage-art'
# Validate the pinned production profile before any output mutation.
$receipts=@();$total=0
$profile=@{}
foreach($role in @('house','street')){
 $font=if($role -eq 'house'){'C:/Windows/Fonts/ARIALNB.TTF'}else{'C:/Windows/Fonts/impact.ttf'}
 $source=if($role -eq 'house'){'src/houseNumbers.ts'}else{'src/streetPlates.ts'}
 $profile[$role]=@{fontSha256=(Get-FileHash -LiteralPath $font -Algorithm SHA256).Hash.ToLowerInvariant();sourceSha256=(Get-FileHash -LiteralPath (Join-Path $repo $source) -Algorithm SHA256).Hash.ToLowerInvariant()}
}
$profilePath=Join-Path $repo 'rust/assets/frontage-art-profile-v1.json'
if($RegenerateProfile){
 # Deliberate source/font profile changes require an explicit separate review.
 [IO.File]::WriteAllText($profilePath,(ConvertTo-Json -InputObject $profile -Depth 4 -Compress),[Text.UTF8Encoding]::new($false))
}else{
 $pinned=Get-Content -LiteralPath $profilePath -Encoding UTF8 -Raw|ConvertFrom-Json
 foreach($role in @('house','street')){foreach($key in @('fontSha256','sourceSha256')){
  if($pinned.$role.$key -cne $profile[$role][$key]){throw ('pinned frontage '+$role+' '+$key+' mismatch; profile unchanged')}
 }}
}
New-Item -ItemType Directory -Force -Path $output|Out-Null
foreach($row in $rows){
 $role=[string]$row.role;$text=[string]$row.text
 if($role -notin @('house','street') -or !$text -or $text.Length -gt 160){throw 'actual label request shape'}
 $font=if($role -eq 'house'){'C:/Windows/Fonts/ARIALNB.TTF'}else{'C:/Windows/Fonts/impact.ttf'}
 $source=if($role -eq 'house'){'src/houseNumbers.ts'}else{'src/streetPlates.ts'}
 $keyBytes=[Text.Encoding]::UTF8.GetBytes($role+[char]0+$text)
 $sha=[Security.Cryptography.SHA256]::Create();try{$key=(($sha.ComputeHash($keyBytes)|ForEach-Object{$_.ToString('x2')}) -join '')}finally{$sha.Dispose()}
 $geometry=[SourceFrontageArtwork]::Make($role,$text)
 $record=[ordered]@{version=1;role=$role;text=$text;source=$source;sourceSha256=(Get-FileHash -LiteralPath (Join-Path $repo $source) -Algorithm SHA256).Hash.ToLowerInvariant();font=[IO.Path]::GetFileName($font);fontSha256=(Get-FileHash -LiteralPath $font -Algorithm SHA256).Hash.ToLowerInvariant();em=64;bounds=$geometry.bounds;contours=$geometry.contours;derivation='Whole resolved text rendered with the Source-specified installed system font through GDI+ outlines. Native vector artwork adaptation; no font binary, glyph library, texture or new material. Ordinary generated graphic use; installed font licence remains external.'}
 $json=ConvertTo-Json -InputObject $record -Depth 20 -Compress
 $bytes=[Text.Encoding]::UTF8.GetBytes($json)
 if($bytes.Length -gt 512KB){throw 'whole label artwork byte bound'}
 [IO.File]::WriteAllBytes((Join-Path $output ($key+'.json')),$bytes)
 $receipts+=,@{key=$key;role=$role;text=$text;bytes=$bytes.Length;points=@($geometry.contours|ForEach-Object{$_.Count}|Measure-Object -Sum).Sum}
 $total+=$bytes.Length
}
$manifest=@();foreach($file in @(Get-ChildItem -LiteralPath $output -Filter '*.json'|Where-Object {$_.BaseName -match '^[a-f0-9]{64}$'}|Sort-Object Name)){if($file.Length -gt 512KB){throw 'existing artwork byte bound'};$art=Get-Content -LiteralPath $file.FullName -Encoding UTF8 -Raw|ConvertFrom-Json;$manifest+=,@{key=$file.BaseName;role=$art.role;text=$art.text;bytes=$file.Length;sha256=(Get-FileHash -LiteralPath $file.FullName -Algorithm SHA256).Hash.ToLowerInvariant()}};if($manifest.Count -gt 8192){throw 'actual map artwork manifest bound'};[IO.File]::WriteAllText((Join-Path $output 'index.json'),(ConvertTo-Json -InputObject ([ordered]@{version=1;inventoryGeneratorSha256=(Get-FileHash -LiteralPath $PSCommandPath -Algorithm SHA256).Hash.ToLowerInvariant();sources=$profile;artworks=$manifest}) -Depth 10 -Compress),[Text.UTF8Encoding]::new($false))
[ordered]@{requests=$requestPath;requestSha256=(Get-FileHash -LiteralPath $requestPath -Algorithm SHA256).Hash.ToLowerInvariant();output=$output;bytes=$total;artworks=$receipts}|ConvertTo-Json -Depth 10
