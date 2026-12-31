#!/usr/bin/env python3
"""Generate a structurally-realistic .enbx test courseware.

Layout (per reverse-engineered Seewo format):
  [Content_Types].xml, Document.xml, Board.xml, Reference.xml,
  SaveInfoMetadataFile.xml, Slides/Slide_N.xml, Resources/<md5>.png, thumbnail.png
Board.xml <Slides><Item>Id</Item> defines page order; slide files are
deliberately numbered out of order to prove the Id mapping is used.
DisplayRegion is "left,top,height,width" (height before width!).
Colors are #AARRGGBB. Elements with <Animations> are click-to-reveal answers.
"""
import hashlib, io, zipfile
from PIL import Image, ImageDraw

def png_bytes(w, h, draw):
    img = Image.new("RGB", (w, h), (255, 255, 255))
    draw(ImageDraw.Draw(img), w, h)
    buf = io.BytesIO(); img.save(buf, "PNG"); return buf.getvalue()

pic = png_bytes(240, 120, lambda d, w, h: (
    d.rectangle([0, 0, w, h], fill=(30, 120, 220)),
    d.ellipse([70, 15, 170, 105], fill=(245, 200, 30)),
    d.rectangle([0, 95, w, h], fill=(20, 160, 80))))
pic_hash = hashlib.md5(pic).hexdigest()
thumb = png_bytes(320, 180, lambda d, w, h: d.rectangle([0, 0, w, h], fill=(240, 246, 241)))

# Page 1 lives in Slide_2.xml, page 2 in Slide_1.xml, page 3 in Slide_3.xml
slide_a = f"""<?xml version="1.0" encoding="utf-8"?>
<Slide>
  <Id>slide-a</Id>
  <Background>#FFF7FAF8</Background>
  <Elements>
    <Shape>
      <ShapeType>Rectangle</ShapeType>
      <DisplayRegion>60,50,110,1160</DisplayRegion>
      <Fill>#FF00B060</Fill><Stroke>#FF00804A</Stroke><StrokeWidth>3</StrokeWidth>
    </Shape>
    <Text>
      <DisplayRegion>90,68,80,1100</DisplayRegion>
      <Runs>
        <Run><Text>认识三角形</Text><FontSize>54</FontSize><Foreground>#FFFFFFFF</Foreground><Bold>true</Bold></Run>
        <Run><Text>  ·  第一课时</Text><FontSize>30</FontSize><Foreground>#FFFFE08A</Foreground></Run>
      </Runs>
    </Text>
    <Text>
      <DisplayRegion>90,200,60,700</DisplayRegion>
      <Runs>
        <Run><Text>三角形的内角和是 </Text><FontSize>34</FontSize><Foreground>#FF232830</Foreground></Run>
        <Run><Text>180°</Text><FontSize>40</FontSize><Foreground>#FFDC2828</Foreground><Bold>true</Bold></Run>
        <Run><Text>rnt（重点）</Text><FontSize>28</FontSize><Foreground>#FF6E7680</Foreground></Run>
      </Runs>
    </Text>
    <Picture>
      <DisplayRegion>90,300,240,480</DisplayRegion>
      <Source>id://{pic_hash}</Source>
    </Picture>
    <Group>
      <DisplayRegion>680,300,220,420</DisplayRegion>
      <Elements>
        <Shape>
          <ShapeType>Ellipse</ShapeType>
          <DisplayRegion>10,10,180,380</DisplayRegion>
          <Fill>#FFE8F4FF</Fill><Stroke>#FF1E64DC</Stroke><StrokeWidth>4</StrokeWidth>
        </Shape>
        <Text>
          <DisplayRegion>90,80,60,260</DisplayRegion>
          <Runs><Run><Text>组合元素</Text><FontSize>36</FontSize><Foreground>#FF1E64DC</Foreground><Bold>true</Bold></Run></Runs>
        </Text>
      </Elements>
    </Group>
    <Video>
      <DisplayRegion>90,570,110,420</DisplayRegion>
      <Source>id://deadbeefdeadbeefdeadbeefdeadbeef</Source>
    </Video>
    <Text>
      <DisplayRegion>680,570,80,460</DisplayRegion>
      <Runs><Run><Text>答案：180°，点击后出现</Text><FontSize>34</FontSize><Foreground>#FFDC2828</Foreground><Bold>true</Bold></Run></Runs>
      <Animations><Animation Type="Appear" Trigger="Click"/></Animations>
    </Text>
  </Elements>
</Slide>"""

slide_b = """<?xml version="1.0" encoding="utf-8"?>
<Slide>
  <Id>slide-b</Id>
  <Elements>
    <Text>
      <DisplayRegion>90,70,80,900</DisplayRegion>
      <Runs><Run><Text>课堂练习（第2页）</Text><FontSize>48</FontSize><Foreground>#FF232830</Foreground><Bold>true</Bold></Run></Runs>
    </Text>
    <Shape>
      <ShapeType>Triangle</ShapeType>
      <DisplayRegion>300,220,340,520</DisplayRegion>
      <Fill>#FFFFF3D6</Fill><Stroke>#FFF08C14</Stroke><StrokeWidth>5</StrokeWidth>
    </Shape>
    <Shape>
      <ShapeType>Line</ShapeType>
      <DisplayRegion>180,620,4,920</DisplayRegion>
      <Stroke>#FF00B060</Stroke><StrokeWidth>4</StrokeWidth>
    </Shape>
  </Elements>
</Slide>"""

slide_c = """<?xml version="1.0" encoding="utf-8"?>
<Slide>
  <Id>slide-c</Id>
  <Elements>
    <Text>
      <DisplayRegion>90,70,80,900</DisplayRegion>
      <Runs><Run><Text>小结（第3页）</Text><FontSize>48</FontSize><Foreground>#FF232830</Foreground><Bold>true</Bold></Run></Runs>
    </Text>
    <Text>
      <DisplayRegion>90,220,200,1000</DisplayRegion>
      <Runs><Run><Text>1. 内角和 180°    2. 两边之和大于第三边</Text><FontSize>34</FontSize><Foreground>#FF464C56</Foreground></Run></Runs>
    </Text>
  </Elements>
</Slide>"""

board = """<?xml version="1.0" encoding="utf-8"?>
<Board>
  <SlideWidth>1280</SlideWidth>
  <SlideHeight>720</SlideHeight>
  <Slides>
    <Item>slide-a</Item>
    <Item>slide-b</Item>
    <Item>slide-c</Item>
  </Slides>
</Board>"""

files = {
    "[Content_Types].xml": '<?xml version="1.0"?><Types/>',
    "Document.xml": '<?xml version="1.0"?><Document><Title>认识三角形</Title></Document>',
    "Board.xml": board,
    "Reference.xml": '<?xml version="1.0"?><Reference/>',
    "SaveInfoMetadataFile.xml": '<?xml version="1.0"?><SaveInfo/>',
    "Slides/Slide_1.xml": slide_b,
    "Slides/Slide_2.xml": slide_a,
    "Slides/Slide_3.xml": slide_c,
    f"Resources/{pic_hash}.png": pic,
    "thumbnail.png": thumb,
}
import os
out = os.path.join(os.path.dirname(os.path.abspath(__file__)), "test.enbx")
with zipfile.ZipFile(out, "w", zipfile.ZIP_DEFLATED) as z:
    for name, data in files.items():
        z.writestr(name, data)
print(out, os.path.getsize(out), "bytes, picture hash", pic_hash)
