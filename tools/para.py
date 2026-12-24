# SPDX-License-Identifier: AGPL-3.0-only
# Copyright (C) 2026 Waseem Anjum
import re
t=open('.fixtures/texts/garden.txt',encoding='utf8').read().replace('\r','')
t=t.split('*** START',1)[1].split('***\n',1)[1].split('*** END',1)[0]
parts=re.split(r'\n\n+CHAPTER ([IVXLC]+)\.?\n',t)
chs=[]
for i in range(1,len(parts),2):
    ps=[' '.join(p.split()) for p in parts[i+1].split('\n\n') if p.strip()]
    chs.append((parts[i],ps))
