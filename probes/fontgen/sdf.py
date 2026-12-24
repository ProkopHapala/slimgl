import sys, numpy as np
from PIL import Image, ImageDraw, ImageFont
from scipy.ndimage import distance_transform_edt as edt
out=sys.argv[1]; W,H,K,SP=16,32,16,4.0   # cell texels, supersample, spread in texels
f=ImageFont.truetype("/usr/share/fonts/truetype/dejavu/DejaVuSansMono.ttf", int(H*K*0.80))
adv=f.getlength("M"); asc,desc=f.getmetrics()
at=np.zeros((6*H,16*W),np.uint8)
for g in range(95):
    im=Image.new("L",(W*K,H*K),0); ImageDraw.Draw(im).text(((W*K-adv)/2,(H*K-asc-desc)/2),chr(32+g),font=f,fill=255)
    m=np.array(im)>127
    sd=(edt(m)-edt(~m))/K if m.any() else np.full(m.shape,-SP)
    lo=sd.reshape(H,K,W,K).mean((1,3)); r,c=divmod(g,16)
    at[r*H:r*H+H,c*W:c*W+W]=np.clip(127.5+127.5*lo/SP,0,255).astype(np.uint8)
at.tofile(out); print(at.shape,at.nbytes,"adv/cellW",adv/(W*K),"asc+desc/cellH",(asc+desc)/(H*K))
