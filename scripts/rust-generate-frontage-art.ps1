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
# A source/font migration needs its own reviewed profile change. This producer
# only consumes the compiled profile and never silently migrates it.
if($RegenerateProfile){throw 'profile regeneration is a separate reviewed operation; matching artwork generator never writes the profile'}
# Use a bounded streaming hash directly; Windows PowerShell launched from pwsh
# must not depend on the caller's PSModulePath finding the Get-FileHash wrapper.
function FileHash([string]$path){$stream=[IO.File]::OpenRead((Resolve-Path -LiteralPath $path).ProviderPath);$sha=[Security.Cryptography.SHA256]::Create();try{return (($sha.ComputeHash($stream)|ForEach-Object{$_.ToString('x2')}) -join '')}finally{$sha.Dispose();$stream.Dispose()}}
function BytesHash([byte[]]$bytes){$sha=[Security.Cryptography.SHA256]::Create();try{return (($sha.ComputeHash($bytes)|ForEach-Object{$_.ToString('x2')}) -join '')}finally{$sha.Dispose()}}
$requestPath=(Resolve-Path -LiteralPath $Requests).Path
if((Get-Item -LiteralPath $requestPath).Length -gt 2MB){throw 'actual resolved request byte bound'}
$inputRequests=Get-Content -LiteralPath $requestPath -Encoding UTF8 -Raw|ConvertFrom-Json
$inventory=$inputRequests.PSObject.Properties['requests']
$rows=if($inventory){@($inputRequests.requests)}else{@($inputRequests)}
if($inventory){
 if($inputRequests.version -ne 2 -or $inputRequests.source_index_sha256 -cnotmatch '^[a-f0-9]{64}$'){throw 'actual frontage inventory provenance'}
 $indexHash=(FileHash (Join-Path $Data 'index.json'))
 if($indexHash -cne $inputRequests.source_index_sha256){throw 'actual frontage inventory belongs to another map index'}
}
if($rows.Count -gt 8192){throw 'resolved artwork request count'}
foreach($row in $rows){if($row.role -cnotin @('house','street') -or !($row.text -is [string]) -or !$row.text -or $row.text.Length -gt 160){throw 'actual label request shape'}}
$output=Join-Path (Resolve-Path -LiteralPath $Data).Path 'native-frontage-art'
$profilePath=Join-Path $repo 'rust/assets/frontage-art-profile-v1.json'
$pinned=Get-Content -LiteralPath $profilePath -Encoding UTF8 -Raw|ConvertFrom-Json
# These exact files differ only by their152/157 newline encodings. Neither a
# generic normalizer nor a new source digest can pass this explicit tuple gate.
$known=@{
 house=@{lf=@{bytes=7768;sha='35250ccfcb576cff83e1ceaad014c72da925302cb03102296a7d1d5e192d105f'};crlf=@{bytes=7920;sha='0d6c6582a8def1e087ec490c0b2e49be5b07c4ccd7c000a54d16034a8ceec55e'}}
 street=@{lf=@{bytes=7948;sha='948ec55e34f54be5b1ab04e4011fafb24a07c4e0d177b7b0f3e0941993562086'};crlf=@{bytes=8105;sha='cb0bf5e6c748796505593805d847fae5654f813c094e35ab7df28429efdfeff7'}}
}
$profile=@{};$evidence=@{}
foreach($role in @('house','street')){
 $font=if($role -eq 'house'){'C:/Windows/Fonts/ARIALNB.TTF'}else{'C:/Windows/Fonts/impact.ttf'}
 $source=if($role -eq 'house'){'src/houseNumbers.ts'}else{'src/streetPlates.ts'}
 $file=Get-Item -LiteralPath (Join-Path $repo $source)
 $pair=$known[$role];if($file.Length -notin @($pair.lf.bytes,$pair.crlf.bytes)){throw ('unknown frontage '+$role+' source byte count; profile unchanged')}
 $actual=(FileHash $file.FullName)
 $actualEncoding=if($file.Length -eq $pair.lf.bytes -and $actual -ceq $pair.lf.sha){'lf'}elseif($file.Length -eq $pair.crlf.bytes -and $actual -ceq $pair.crlf.sha){'crlf'}else{throw ('unknown frontage '+$role+' source digest; profile unchanged')}
 $reference=$pinned.$role.sourceSha256
 $referenceEncoding=if($reference -ceq $pair.lf.sha){'lf'}elseif($reference -ceq $pair.crlf.sha){'crlf'}else{throw ('unknown pinned frontage '+$role+' source digest; profile unchanged')}
 $fontHash=(FileHash $font)
 if($fontHash -cne $pinned.$role.fontSha256){throw ('pinned frontage '+$role+' fontSha256 mismatch; profile unchanged')}
 $profile[$role]=@{fontSha256=$fontHash;sourceSha256=$reference}
 $evidence[$role]=[ordered]@{sourceSha256=$reference;sourceBytesSha256=$actual;actualBytes=$file.Length;referenceBytes=$pair[$referenceEncoding].bytes;actualEncoding=$actualEncoding;referenceEncoding=$referenceEncoding;byteEquivalence='exact-known-LF-CRLF-pair';lfSha256=$pair.lf.sha;crlfSha256=$pair.crlf.sha}
}
# Validate the complete existing bank before writing anything. Kept artwork bytes
# are never regenerated merely to add provenance to a newer manifest.
$existing=@();if(Test-Path -LiteralPath $output){$existing=@(Get-ChildItem -LiteralPath $output -Filter '*.json'|Where-Object {$_.BaseName -match '^[a-f0-9]{64}$'}|Sort-Object Name)}
# Offline union of bounded batches. Runtime reads only individual hashed labels.
if($existing.Count -gt 32768){throw 'actual map artwork manifest bound'}
$priorEntries=@{};$union=@{}
$oldIndex=Join-Path $output 'index.json'
if(Test-Path -LiteralPath $oldIndex){
 if((Get-Item -LiteralPath $oldIndex).Length -gt 16MB){throw 'existing artwork inventory byte bound'}
 $old=Get-Content -LiteralPath $oldIndex -Encoding UTF8 -Raw|ConvertFrom-Json
 if($old.version -ne 1 -or $old.artworks.Count -gt 32768){throw 'existing artwork inventory shape'}
 foreach($entry in $old.artworks){if($priorEntries.ContainsKey($entry.key)){throw 'duplicate existing artwork inventory key'};$priorEntries[$entry.key]=$entry}
}
foreach($file in $existing){
 if($file.Length -gt 512KB){throw 'existing artwork byte bound'}
 $art=Get-Content -LiteralPath $file.FullName -Encoding UTF8 -Raw|ConvertFrom-Json
 if($art.role -cnotin @('house','street') -or !($art.text -is [string]) -or !$art.text -or $art.text.Length -gt 160){throw 'existing artwork role/text'}
 $source=if($art.role -eq 'house'){'src/houseNumbers.ts'}else{'src/streetPlates.ts'}
 $key=BytesHash ([Text.Encoding]::UTF8.GetBytes($art.role+[char]0+$art.text))
 if($file.BaseName -cne $key -or $art.source -cne $source -or $art.sourceSha256 -cne $profile[$art.role].sourceSha256 -or $art.fontSha256 -cne $profile[$art.role].fontSha256){throw 'existing artwork source/font/key provenance'}
 $union[$key]=$true
 if($priorEntries.ContainsKey($key)){
  $entry=$priorEntries[$key];$sha=(FileHash $file.FullName)
  if($entry.key -cne $key -or $entry.role -cne $art.role -or $entry.text -cne $art.text -or $entry.bytes -ne $file.Length -or $entry.sha256 -cne $sha){throw 'existing artwork inventory/file identity'}
 }
}
foreach($entry in $priorEntries.Values){if(!$union.ContainsKey($entry.key)){throw 'existing artwork inventory file absent'}}
foreach($row in $rows){$union[(BytesHash ([Text.Encoding]::UTF8.GetBytes($row.role+[char]0+$row.text)))]=$true}
if($union.Count -gt 32768){throw 'actual map artwork manifest union bound'}
New-Item -ItemType Directory -Force -Path $output|Out-Null
$receipts=@();$total=0
foreach($row in $rows){
 $role=[string]$row.role;$text=[string]$row.text
 $font=if($role -eq 'house'){'C:/Windows/Fonts/ARIALNB.TTF'}else{'C:/Windows/Fonts/impact.ttf'}
 $source=if($role -eq 'house'){'src/houseNumbers.ts'}else{'src/streetPlates.ts'}
 $key=BytesHash ([Text.Encoding]::UTF8.GetBytes($role+[char]0+$text))
 $path=Join-Path $output ($key+'.json')
 if(Test-Path -LiteralPath $path){$receipts+=,@{key=$key;role=$role;text=$text;kept=$true;bytes=(Get-Item -LiteralPath $path).Length};continue}
 $geometry=[SourceFrontageArtwork]::Make($role,$text)
 $record=[ordered]@{version=1;role=$role;text=$text;source=$source;sourceSha256=$profile[$role].sourceSha256;sourceBytesSha256=$evidence[$role].sourceBytesSha256;sourceByteEvidence=$evidence[$role];font=[IO.Path]::GetFileName($font);fontSha256=$profile[$role].fontSha256;em=64;bounds=$geometry.bounds;contours=$geometry.contours;derivation='Whole resolved text rendered with the Source-specified installed system font through GDI+ outlines. Native vector artwork adaptation; no font binary, glyph library, texture or new material. Ordinary generated graphic use; installed font licence remains external.'}
 $json=ConvertTo-Json -InputObject $record -Depth 20 -Compress
 $bytes=[Text.Encoding]::UTF8.GetBytes($json)
 if($bytes.Length -gt 512KB){throw 'whole label artwork byte bound'}
 [IO.File]::WriteAllBytes($path,$bytes)
 $receipts+=,@{key=$key;role=$role;text=$text;kept=$false;bytes=$bytes.Length;points=@($geometry.contours|ForEach-Object{$_.Count}|Measure-Object -Sum).Sum}
 $total+=$bytes.Length
}
$manifest=@();foreach($file in @(Get-ChildItem -LiteralPath $output -Filter '*.json'|Where-Object {$_.BaseName -match '^[a-f0-9]{64}$'}|Sort-Object Name)){if($file.Length -gt 512KB){throw 'existing artwork byte bound'};$art=Get-Content -LiteralPath $file.FullName -Encoding UTF8 -Raw|ConvertFrom-Json;if($priorEntries.ContainsKey($file.BaseName)){$manifest+=,$priorEntries[$file.BaseName]}else{$manifest+=,@{key=$file.BaseName;role=$art.role;text=$art.text;bytes=$file.Length;sha256=(FileHash $file.FullName)}}};if($manifest.Count -gt 32768){throw 'actual map artwork manifest bound'};[IO.File]::WriteAllText((Join-Path $output 'index.json'),(ConvertTo-Json -InputObject ([ordered]@{version=1;inventoryGeneratorSha256=(FileHash $PSCommandPath);sources=$profile;sourceByteEvidence=$evidence;artworks=$manifest}) -Depth 10 -Compress),[Text.UTF8Encoding]::new($false))
[ordered]@{requests=$requestPath;requestSha256=(FileHash $requestPath);output=$output;bytes=$total;sourceByteEvidence=$evidence;artworks=$receipts}|ConvertTo-Json -Depth 10
