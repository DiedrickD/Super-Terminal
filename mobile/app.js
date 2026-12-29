'use strict';
// The secret stays in this page: browsers never send what follows the hash.
const secret=location.hash.slice(1),open=document.querySelector('#open');
const fits=/^[\w-]{43}$/.test(secret);
open.hidden=!fits;
document.querySelector('#stale').hidden=fits;
if(fits)open.href='superterminal://'+location.host+'/#'+secret;
