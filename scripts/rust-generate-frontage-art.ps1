# Whole resolved label artwork, never reusable font/glyph software. Source uses
# these installed system fonts. The source and font bytes are pinned in each
# artwork receipt; no font binary is copied. Ordinary generated graphic use only.
param([Parameter(Mandatory=$true)][string]$Requests,[Parameter(Mandatory=$true)][string]$Data)
$ErrorActionPreference='Stop'
if($PSVersionTable.PSEdition -eq 'Core'){ & powershell.exe -NoProfile -ExecutionPolicy Bypass -File $PSCommandPath -Requests $Requests -Data $Data; exit $LASTEXITCODE }
Add-Type -AssemblyName System.Drawing
Add-Type -ReferencedAssemblies System.Drawing -TypeDefinition @'
using System;
using System.Collections.Generic;
using System.Drawing;
using System.Drawing.Drawing2D;
public static class SourceFrontageArtwork {
 public static object Make(string role,string text) {
  if(text.Length==0 || text.Length>160)throw new Exception("actual label text bound");
  var family=role=="house"?"Arial Narrow":role=="street"?"Impact":null;
  if(family==null)throw new Exception("Source label font role");
  using(var font=new FontFamily(family)) using(var path=new GraphicsPath()) {
   path.AddString(text,font,(int)FontStyle.Bold,64,new PointF(0,0),StringFormat.GenericTypographic);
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
   return new {bounds=new float[]{b.X,b.Y,b.Width,b.Height},contours=contours.ToArray()};
  }
 }
}
'@
$repo=Split-Path $PSScriptRoot -Parent
$requestPath=(Resolve-Path -LiteralPath $Requests).Path
if((Get-Item -LiteralPath $requestPath).Length -gt 2MB){throw 'actual resolved request byte bound'}
$rows=Get-Content -LiteralPath $requestPath -Raw|ConvertFrom-Json
if($rows.Count -gt 8192){throw 'resolved artwork request count'}
$output=Join-Path (Resolve-Path -LiteralPath $Data).Path 'native-frontage-art'
New-Item -ItemType Directory -Force -Path $output|Out-Null
$receipts=@();$total=0
$profile=@{}
foreach($role in @('house','street')){
 $font=if($role -eq 'house'){'C:/Windows/Fonts/ARIALNB.TTF'}else{'C:/Windows/Fonts/impact.ttf'}
 $source=if($role -eq 'house'){'src/houseNumbers.ts'}else{'src/streetPlates.ts'}
 $profile[$role]=@{fontSha256=(Get-FileHash -LiteralPath $font -Algorithm SHA256).Hash.ToLowerInvariant();sourceSha256=(Get-FileHash -LiteralPath (Join-Path $repo $source) -Algorithm SHA256).Hash.ToLowerInvariant()}
}
[IO.File]::WriteAllText((Join-Path $repo 'rust/assets/frontage-art-profile-v1.json'),(ConvertTo-Json -InputObject $profile -Depth 4 -Compress),[Text.UTF8Encoding]::new($false))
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
[ordered]@{requests=$requestPath;requestSha256=(Get-FileHash -LiteralPath $requestPath -Algorithm SHA256).Hash.ToLowerInvariant();output=$output;bytes=$total;artworks=$receipts}|ConvertTo-Json -Depth 10
