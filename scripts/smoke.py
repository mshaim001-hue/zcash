import json, time, urllib.request, urllib.error
import sys
base=sys.argv[1].rstrip('/') if len(sys.argv)>1 else 'http://127.0.0.1:8080'
opener=urllib.request.build_opener(urllib.request.ProxyHandler({}))
with opener.open(base+'/api/demo',timeout=4) as r: demo=json.load(r)
for label,body,expected in [('real testnet tx',demo,'verified'),('wrong block',{**demo,'expected_height':demo['expected_height']+1},'height_mismatch'),('malformed ID',{**demo,'txid':'invalid'},'invalid_txid')]:
    start=time.monotonic()
    request=urllib.request.Request(base+'/api/verify',data=json.dumps(body).encode(),headers={'Content-Type':'application/json'})
    try: x=opener.open(request,timeout=100)
    except urllib.error.HTTPError as e: x=e
    result=json.load(x)
    print(label,x.code,round(time.monotonic()-start,3),result,flush=True)
    assert (result.get('code') or result.get('status'))==expected
    if expected=='verified': assert result['height']==demo['expected_height'] and result['ironwood_actions']>=1 and len(result['nodes'])==2

