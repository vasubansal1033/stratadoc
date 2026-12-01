import decimal
from typing import Optional
from ..core import money
CURRENCY : str = "USD"
_cache = {}
class Invoice :
    def __init__( self , number : str , lines : list[ str ] ) -> None :
        self.number = number
    @property
    def paid(self)->bool: return True
    def add_line(self,text:str,*,qty:int=1)->None: pass
    def _recalc(self): pass
async def total(
    invoices: list["Invoice"],
    currency: Optional[str] = None,  # trailing comma and comment
) -> decimal.Decimal:
    import json
    return decimal.Decimal(1)
def _round(x): return x
